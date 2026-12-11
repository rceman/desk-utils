# DeskUtils Windows setup: build, install, autostart, and launch the always-on tray.
# Run from a Windows checkout of this repository:
#   powershell -ExecutionPolicy Bypass -File .\Setup-WindowsHelper.ps1
# Elevated CPU-temperature mode (run setup itself as Administrator):
#   powershell -ExecutionPolicy Bypass -File .\Setup-WindowsHelper.ps1 -Elevated

param(
    [string]$InstallDir = '',
    [switch]$NoBuild,
    [switch]$Elevated,
    [switch]$PersistWorksnapsKey,
    [switch]$AllowUserWritableElevated
)

$ErrorActionPreference = 'Stop'
if ([string]::IsNullOrWhiteSpace($InstallDir)) {
    $InstallDir = if ($Elevated) { Join-Path $env:ProgramFiles 'DeskUtils' } else { 'C:\Tools\diskhound' }
}
if ($Elevated -and -not $AllowUserWritableElevated) {
    $programFiles = @($env:ProgramFiles, ${env:ProgramFiles(x86)}) | Where-Object { -not [string]::IsNullOrWhiteSpace($_) }
    $fullInstallDir = [System.IO.Path]::GetFullPath($InstallDir).TrimEnd('\')
    $isProtected = $false
    foreach ($root in $programFiles) {
        $fullRoot = [System.IO.Path]::GetFullPath($root).TrimEnd('\')
        if ($fullInstallDir.Equals($fullRoot, [System.StringComparison]::OrdinalIgnoreCase) -or
            $fullInstallDir.StartsWith("$fullRoot\", [System.StringComparison]::OrdinalIgnoreCase)) {
            $isProtected = $true
        }
    }
    if (-not $isProtected) {
        throw "Elevated setup refuses a user-writable InstallDir '$InstallDir'. Use the Program Files default or pass -AllowUserWritableElevated explicitly."
    }
}
$RepoRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$TargetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $RepoRoot 'target' }
$BuiltTraySource = Join-Path $TargetDir 'release\sysmon_tray.exe'
$PackagedTraySource = Join-Path $RepoRoot 'sysmon_tray.exe'
$TraySource = if (Test-Path $BuiltTraySource) { $BuiltTraySource } else { $PackagedTraySource }
$BuiltDiskSource = Join-Path $TargetDir 'release\diskhound.exe'
$PackagedDiskSource = Join-Path $RepoRoot 'diskhound.exe'
$DiskSource = if (Test-Path $BuiltDiskSource) { $BuiltDiskSource } else { $PackagedDiskSource }
$TrayExe = Join-Path $InstallDir 'sysmon_tray.exe'

if (-not $NoBuild) {
    Push-Location $RepoRoot
    try {
        cargo build --release --bin sysmon_tray
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed for sysmon_tray with exit code $LASTEXITCODE" }
        cargo build --release --bin diskhound
        if ($LASTEXITCODE -ne 0) {
            Write-Warning 'diskhound build failed; the tray will still be installed and any existing diskhound.exe will be kept.'
        }
    } finally {
        Pop-Location
    }
}

if (-not (Test-Path $TraySource)) { throw "Missing $TraySource. Build first or omit -NoBuild." }
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

# Stop the tray instance locking this install location. Windows hides
# ExecutablePath/CommandLine for elevated processes, and the tray is a singleton,
# so an inaccessible sysmon_tray.exe process is also treated as the instance to replace.
function Get-TrayProcessesToStop {
    Get-CimInstance Win32_Process -Filter "Name='sysmon_tray.exe'" -ErrorAction SilentlyContinue |
        Where-Object { $_.ExecutablePath -eq $TrayExe -or [string]::IsNullOrWhiteSpace($_.ExecutablePath) }
}

$existing = @(Get-TrayProcessesToStop)
foreach ($p in $existing) {
    Stop-Process -Id $p.ProcessId -Force -ErrorAction SilentlyContinue
}
Start-Sleep -Milliseconds 800

$stillRunning = @(Get-TrayProcessesToStop)
if ($stillRunning.Count -gt 0) {
    $taskkillArgs = '/F ' + (($stillRunning | ForEach-Object { "/PID $($_.ProcessId)" }) -join ' ')
    try {
        Start-Process -FilePath 'taskkill.exe' -ArgumentList $taskkillArgs -Verb RunAs -Wait -ErrorAction Stop
    } catch {
        throw "Could not stop the already-running sysmon_tray.exe. Close it from the tray menu or approve the UAC prompt, then rerun the installer."
    }
    Start-Sleep -Milliseconds 800
    $stillRunning = @(Get-TrayProcessesToStop)
    if ($stillRunning.Count -gt 0) {
        throw 'The old sysmon_tray.exe is still running; close it from the tray menu, then rerun the installer.'
    }
}

if ($TraySource -ne $TrayExe) { Copy-Item $TraySource $TrayExe -Force }
$diskTarget = Join-Path $InstallDir 'diskhound.exe'
if ((Test-Path $DiskSource) -and ($DiskSource -ne $diskTarget)) { Copy-Item $DiskSource $diskTarget -Force }
foreach ($extra in @('diskhound.exe.manifest', 'diskhound.ico')) {
    $src = Join-Path $RepoRoot $extra
    if (Test-Path $src) { Copy-Item $src (Join-Path $InstallDir $extra) -Force }
}

foreach ($tool in @('scrollshot', 'dts_to_ac3')) {
    $toolTarget = Join-Path $InstallDir "tools\$tool"
    New-Item -ItemType Directory -Force -Path $toolTarget | Out-Null
    $toolSource = Join-Path $RepoRoot "tools\$tool"
    if (Test-Path $toolSource) {
        Get-ChildItem $toolSource -File |
            Where-Object { $_.Extension -in '.py', '.cmd', '.md' } |
            ForEach-Object { Copy-Item $_.FullName (Join-Path $toolTarget $_.Name) -Force }
    }
}

# Portable packages may carry the full VideoToolkit runtime beside the tray.
# It is binary/large, so it is not stored in the git repository itself.
$videoToolkitSource = Join-Path $RepoRoot 'tools\video_toolkit'
if (Test-Path (Join-Path $videoToolkitSource 'VideoToolkit.exe')) {
    $videoToolkitTarget = Join-Path $InstallDir 'tools\video_toolkit'
    New-Item -ItemType Directory -Force -Path $videoToolkitTarget | Out-Null
    Copy-Item (Join-Path $videoToolkitSource '*') $videoToolkitTarget -Recurse -Force
}

# Keep the Worksnaps token out of source/config when requested: store it as a
# per-user environment variable so the tray can read it after reboot/logon.
if ($PersistWorksnapsKey) {
    if (-not $env:WORKSNAPS_API_KEY) {
        throw 'WORKSNAPS_API_KEY is not set in the current shell; refusing to persist an empty key.'
    }
    [Environment]::SetEnvironmentVariable('WORKSNAPS_API_KEY', $env:WORKSNAPS_API_KEY, 'User')
    Write-Host 'Persisted WORKSNAPS_API_KEY as a per-user environment variable.'
}

$shell = New-Object -ComObject WScript.Shell
$startupLink = Join-Path ([Environment]::GetFolderPath('Startup')) 'DeskUtils Tray.lnk'
$taskName = 'DeskUtils Tray'

if ($Elevated) {
    # Highest-privilege logon task: required for CPU temperature through PawnIO.
    $action = New-ScheduledTaskAction -Execute $TrayExe -WorkingDirectory $InstallDir
    $trigger = New-ScheduledTaskTrigger -AtLogOn
    $principal = New-ScheduledTaskPrincipal -UserId "$env:USERDOMAIN\$env:USERNAME" -LogonType Interactive -RunLevel Highest
    Register-ScheduledTask -TaskName $taskName -Action $action -Trigger $trigger -Principal $principal -Force | Out-Null
    Remove-Item $startupLink -Force -ErrorAction SilentlyContinue
    Write-Host "Registered elevated logon task '$taskName'."
} else {
    Unregister-ScheduledTask -TaskName $taskName -Confirm:$false -ErrorAction SilentlyContinue
    $shortcut = $shell.CreateShortcut($startupLink)
    $shortcut.TargetPath = $TrayExe
    $shortcut.WorkingDirectory = $InstallDir
    $shortcut.IconLocation = "$TrayExe,0"
    $shortcut.Description = 'DeskUtils always-on Windows helper tray'
    $shortcut.Save()
    Write-Host "Installed startup shortcut: $startupLink"
}

# Start Menu entry for manual recovery/launch.
$startMenuDir = Join-Path ([Environment]::GetFolderPath('StartMenu')) 'Programs\DeskUtils'
New-Item -ItemType Directory -Force -Path $startMenuDir | Out-Null
$menuShortcut = $shell.CreateShortcut((Join-Path $startMenuDir 'DeskUtils Tray.lnk'))
$menuShortcut.TargetPath = $TrayExe
$menuShortcut.WorkingDirectory = $InstallDir
$menuShortcut.IconLocation = "$TrayExe,0"
$menuShortcut.Description = 'DeskUtils always-on Windows helper tray'
$menuShortcut.Save()

if ($Elevated) {
    Start-ScheduledTask -TaskName $taskName
} else {
    Start-Process -FilePath $TrayExe -WorkingDirectory $InstallDir
}

Write-Host "DeskUtils installed to $InstallDir"
Write-Host 'Right-click the tray icon -> Open config to edit actions/integrations.'
Write-Host 'For Worksnaps, right-click the tray widget -> Worksnaps API token, paste the token, and click Apply.'
