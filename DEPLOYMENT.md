# Deployment

Authoritative source: `/home/therceman/git/diskhound` (WSL). Windows-side copies are
**generated build staging only**; `C:\Tools\diskhound` is **runtime output only**.
Never edit source on the Windows side.

## Commands (run from WSL)

| Target | Command |
|---|---|
| ScrollShot | `python3 scripts/deploy_scrollshot.py` |
| sysmon_tray | `python3 scripts/deploy_sysmon_tray.py [--elevated]` |
| diskhound | `python3 scripts/deploy_diskhound.py [--launch]` |

`--elevated` relaunches the tray via UAC after publish (required for CPU temp —
PawnIO `open` returns `0x80070005` without admin). The script also detects a
non-elevated failure and retries elevated once automatically.

## Normal Windows setup / autostart

From a Windows checkout of this repository:

```powershell
powershell -ExecutionPolicy Bypass -File .\Setup-WindowsHelper.ps1
```

From a portable package that already contains `sysmon_tray.exe` beside the
script, Rust/cargo is not needed: unzip it and double-click
`Install-DeskUtils.cmd`. The full portable package also carries VideoToolkit
and ffmpeg under `tools\video_toolkit`, so the VideoToolkit and DTS-to-AC3
actions work relative to the install directory instead of requiring a separate
`C:\Tools\VideoToolkit` layout. The command-line equivalent is:

```powershell
powershell -ExecutionPolicy Bypass -File .\Setup-WindowsHelper.ps1 -NoBuild
```

From source this builds `sysmon_tray.exe` and also builds `diskhound.exe` when
the local Rust linker has the required Windows import libraries. In either mode
it installs under `C:\Tools\diskhound` by default, copies ScrollShot and
DTS-to-AC3 runtime files, creates a per-user Startup shortcut, adds a Start Menu recovery
shortcut, and launches the tray. For elevated CPU-temperature mode, run
PowerShell as Administrator and use:

```powershell
powershell -ExecutionPolicy Bypass -File .\Setup-WindowsHelper.ps1 -Elevated
```

Elevated mode registers a highest-privilege `DeskUtils Tray` logon task instead
of the Startup shortcut. For security it installs to `%ProgramFiles%\DeskUtils`
by default; custom user-writable elevated install dirs are refused unless
`-AllowUserWritableElevated` is passed explicitly.

## Tray configuration

`sysmon_tray.exe` creates `%LOCALAPPDATA%\DeskUtils\sysmon_tray.json` on first
run and migrates an older exe-adjacent config once. Right-click the taskbar
widget (or the tray icon) → **Open config** to edit it,
then right-click again → **Refresh**. Windows can hide the small tray icon in
the overflow chevron, so the taskbar widget is the primary always-visible UI;
right-clicking it opens the same menu even when the icon is hidden.

- `actions`: custom shell actions shown at the top of the tray menu. Use
  `{exe_dir}`, `{home}`, or `%ENVVAR%` placeholders in paths. This is where
  VideoToolkit, ScrollShot, DTS-to-AC3, diskhound, or any future Windows helper
  action is added/removed/reordered. New built-in actions are migrated into
  existing configs once; deleting one permanently is safe after that migration.
- `integrations`: account/status cells appended after the hardware cells.
  Supported `type` values: `devin`, `codex`, `worksnaps`. Duplicate an entry
  with a new `id`, `label`, cache path, or credentials path when adding another
  account.
- `widget`: width/x-offset/font sizing; **Widget settings** writes back into
  the same JSON file.

Worksnaps reads `api_key` in the `worksnaps` integration entry first, or
`WORKSNAPS_API_KEY` from the process/user environment when that field is empty.
The easiest path is right-click widget/tray → **Worksnaps API token**, paste the
token into the masked field, and click **Apply**; it is stored in the per-user
JSON config. To persist the token as a per-user environment variable during setup:

```powershell
$env:WORKSNAPS_API_KEY = '<token>'
.\Setup-WindowsHelper.ps1 -PersistWorksnapsKey
```

The widget cell is compact `WORKSNAPS day/week/month` in decimal hours
(for example `0.5h/35h/123h`). **Widget settings** exposes `WRK dec` (`2` by default,
`0`/`1`/`2` for decimal places); trailing zeroes are trimmed, so 30 minutes renders
as `0.5h` rather than being rounded to `1h`. Day/week/month segments are colored independently:
orange for a workday daily warning under 4h or the Thursday weekly warning when
40h can no longer be closed with 18h over the next two days; yellow for daily
over 8h, weekly over 40h, or monthly over 160h; otherwise white. The popup shows
worked/target/left/overtime for today, this week, and this month; the month
target is calculated as Mon-Fri workdays × 8h. Project/user IDs are
auto-discovered when left at `0`; they can be pinned in JSON if the API token
can access multiple projects/users.

## Paths

- **Source (authoritative):** `~/git/diskhound`
- **Build staging (ephemeral, per target):** `C:\Tools\dh-build-{sysmon,diskhound}`
- **Runtime output:** `C:\Tools\diskhound\`
- **ScrollShot log:** `C:\Users\therceman\Pictures\Screenshots\ScrollShot\scrollshot.log`
- **PawnIO diag:** `%TEMP%\sysmon-pawnio.log`

## Prerequisites

- `powershell.exe` reachable from WSL; `cargo`/`rustc` on Windows PATH
- Python/`pythonw.exe` on PATH for DTS-to-AC3; ScrollShot currently expects `C:\Program Files\Python312\pythonw.exe` (+ mss/Pillow/numpy)
- For DTS-to-AC3 under elevated tray mode, ffmpeg must be under `%ProgramFiles%`/`%ProgramFiles(x86)%` with no standard-user write access in that tree; user-profile WinGet ffmpeg is intentionally refused there to avoid elevated binary replacement
- PawnIO installed (`C:\Program Files\PawnIO\PawnIOLib.dll`) for CPU temp
- Admin rights for elevated tray mode (UAC prompt appears)

## What the scripts enforce

- **Serialization:** `/tmp/diskhound-deploy.lock` — one deploy at a time
- **Build:** `exit $LASTEXITCODE` propagation; cargo/mt failure aborts before publish
- **Manifest:** embedded into the *staged* exe; a mt failure never touches the live binary
- **Stop/wait:** only processes whose CommandLine contains the deployed path are
  killed (e.g. `diskhound\sysmon_tray.exe`, `scrollshot.py` under the tools path);
  other checkouts and unrelated pythonw GUIs are untouched. Waits up to 15s for
  exit and fails loudly if a process survives (e.g. an elevated sibling —
  kill it via Task Manager or an elevated taskkill)
- **Publish:** stage as `.new` → sha256-verify → atomic `os.replace`; on failure
  the previous binary stays untouched
- **Activate + verify (fresh, never stale):**
  - scrollshot: NEW pythonw PID + `panel ready` appended after deploy offset
  - sysmon_tray: NEW PID by CommandLine + `pawnio` diag checked for its PID —
    `cpu_temp_ready` (computed temp) = OK; `0x80070005` = auto-retry elevated; anything else = FAIL
  - diskhound: hash-verified publish; `--launch` starts it explicitly
- **Process discovery errors raise** — a failed WMI/JSON read never becomes
  "no processes" / silent success

## CPU temp diagnostics

`%TEMP%\sysmon-pawnio.log` shows the init chain per PID: `LoadLibrary` →
`open hr=` → `load hr=` → `ready` → `msr=`. `0x80070005` = needs admin;
`missing export` = wrong binary/source; `another instance still holds the
mutex` = another tray (often elevated) already owns the singleton.

## Rollback

`git revert <sha>` and re-run the deploy script. The `.new` staging step means a
failed publish never leaves a half-written binary; the last good exe stays live.

## Done when

- ScrollShot: fresh `panel ready` in log for the new PID
- sysmon_tray: process up + `ready`/`msr=` pawnio lines for its PID
- diskhound: deployed hash matches build output
