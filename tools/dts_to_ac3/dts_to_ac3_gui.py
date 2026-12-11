import tkinter as tk
import tkinter.ttk as ttk
from tkinter import filedialog, messagebox
import subprocess
import os
import shutil
import threading
import re
import glob
import ctypes
import base64

STARTUPINFO = subprocess.STARTUPINFO()
STARTUPINFO.dwFlags |= subprocess.STARTF_USESHOWWINDOW
STARTUPINFO.wShowWindow = subprocess.SW_HIDE
FFMPEG_MISSING = (
    "ffmpeg not found, or the available ffmpeg is user-writable while this "
    "converter is elevated. Install ffmpeg under Program Files or run the converter non-elevated."
)


def is_elevated():
    try:
        return bool(ctypes.windll.shell32.IsUserAnAdmin())
    except Exception:
        return False


def standard_user_can_write_fast(path):
    profile = os.environ.get("USERPROFILE", "")
    if profile and os.path.abspath(path).lower().startswith(os.path.abspath(profile).lower() + os.sep):
        return True
    try:
        output = subprocess.check_output(
            ["icacls.exe", path],
            text=True,
            stderr=subprocess.DEVNULL,
            startupinfo=STARTUPINFO,
        )
    except Exception:
        return None

    username = os.environ.get("USERNAME", "").lower()
    userdomain = os.environ.get("USERDOMAIN", "").lower()
    writable_principals = {
        "everyone",
        r"builtin\users",
        r"nt authority\authenticated users",
        username,
        f"{userdomain}\\{username}",
    }
    saw_write_rule = False
    for match in re.finditer(r"([^:\r\n]+):((?:\([^)]+\))+)", output):
        principal = match.group(1).strip().lower()
        rights = re.findall(r"\(([^)]*)\)", match.group(2))
        if not rights:
            continue
        right = rights[-1].upper()
        can_write = any(flag in right for flag in ("F", "M", "W", "D"))
        if principal in writable_principals:
            if can_write:
                return True
            saw_write_rule = True
    return False if saw_write_rule else None


def standard_user_can_write(path):
    """Best-effort ACL check used only when this GUI itself is elevated."""
    fast = standard_user_can_write_fast(path)
    if fast is not None:
        return fast
    escaped_path = path.replace("'", "''")
    ps_script = f"""
$path = '{escaped_path}'
$user = [System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value
Write-Output "USER=$user"
foreach ($ace in (Get-Acl -LiteralPath $path).Access) {{
    try {{
        $sid = $ace.IdentityReference.Translate([System.Security.Principal.SecurityIdentifier]).Value
    }} catch {{
        continue
    }}
    Write-Output "$sid|$($ace.FileSystemRights)|$($ace.AccessControlType)"
}}
"""
    encoded = base64.b64encode(ps_script.encode("utf-16le")).decode("ascii")
    try:
        output = subprocess.check_output(
            [
                "powershell.exe",
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-EncodedCommand",
                encoded,
            ],
            text=True,
            stderr=subprocess.DEVNULL,
            startupinfo=STARTUPINFO,
        )
    except Exception:
        return True

    user_sid = ""
    standard_sids = {"S-1-1-0", "S-1-5-32-545", "S-1-5-11"}
    write_markers = ("fullcontrol", "modify", "write", "delete", "changepermissions", "takeownership")
    for line in output.splitlines():
        line = line.strip()
        if line.startswith("USER="):
            user_sid = line[5:]
            standard_sids.add(user_sid)
            continue
        parts = line.split("|")
        if len(parts) != 3:
            continue
        sid, rights, access = parts
        if sid in standard_sids and access.lower() == "allow":
            if any(marker in rights.lower() for marker in write_markers):
                return True
    return False


def ffmpeg_allowed_when_elevated(path):
    if not is_elevated():
        return True

    full_path = os.path.abspath(path)
    roots = [
        os.environ.get("ProgramFiles", ""),
        os.environ.get("ProgramFiles(x86)", ""),
    ]
    for root in roots:
        if not root:
            continue
        root = os.path.abspath(root)
        root_prefix = root.lower() + os.sep
        if not full_path.lower().startswith(root_prefix):
            continue

        current = full_path
        while True:
            if standard_user_can_write(current):
                return False
            if current.lower() == root.lower():
                return True
            parent = os.path.dirname(current)
            if parent == current:
                return True
            if parent.lower() != root.lower() and not parent.lower().startswith(root_prefix):
                return True
            current = parent
    return False


class DTStoAC3Converter:
    def __init__(self, root):
        self.root = root
        self.root.title("DTS to AC3 Converter")
        self.root.geometry("550x500")

        self.file_paths = []
        self.ffmpeg_path = self.find_ffmpeg()
        self.audio_format = tk.StringVar(value="eac3")
        self.converting = False
        self.cancel_flag = False

        tk.Label(root, text="DTS to AC3 Audio Converter", font=("Arial", 16)).pack(
            pady=10
        )

        btn_frame = tk.Frame(root)
        btn_frame.pack(pady=5)
        tk.Button(
            btn_frame, text="Select Files", command=self.select_files, width=15
        ).pack(side=tk.LEFT, padx=5)
        tk.Button(btn_frame, text="Clear List", command=self.clear_list, width=15).pack(
            side=tk.LEFT, padx=5
        )

        list_frame = tk.Frame(root)
        list_frame.pack(pady=5, fill=tk.BOTH, expand=True, padx=10)
        scrollbar = tk.Scrollbar(list_frame)
        scrollbar.pack(side=tk.RIGHT, fill=tk.Y)
        self.file_listbox = tk.Listbox(
            list_frame, yscrollcommand=scrollbar.set, height=8
        )
        self.file_listbox.pack(side=tk.LEFT, fill=tk.BOTH, expand=True)
        scrollbar.config(command=self.file_listbox.yview)

        format_frame = tk.Frame(root)
        format_frame.pack(pady=10)
        tk.Label(format_frame, text="Audio Format:").grid(row=0, column=0, padx=5)
        tk.Radiobutton(
            format_frame,
            text="E-AC3 (Dolby Digital Plus)",
            variable=self.audio_format,
            value="eac3",
        ).grid(row=0, column=1, sticky="w")
        tk.Radiobutton(
            format_frame,
            text="AC3 (Dolby Digital)",
            variable=self.audio_format,
            value="ac3",
        ).grid(row=1, column=1, sticky="w")

        self.progress = ttk.Progressbar(root, mode="determinate", length=400)
        self.progress.pack(pady=5)

        self.status_label = tk.Label(root, text="Ready")
        self.status_label.pack()

        convert_frame = tk.Frame(root)
        convert_frame.pack(pady=15)
        self.convert_btn = tk.Button(
            convert_frame, text="Convert", command=self.start_convert, width=14
        )
        self.convert_btn.pack(side=tk.LEFT, padx=5)
        self.cancel_btn = tk.Button(
            convert_frame,
            text="Cancel",
            command=self.cancel_convert,
            width=14,
            state=tk.DISABLED,
        )
        self.cancel_btn.pack(side=tk.LEFT, padx=5)

        if not self.ffmpeg_path:
            messagebox.showwarning(
                "Warning", FFMPEG_MISSING
            )

    def find_ffmpeg(self):
        path = shutil.which("ffmpeg")
        bundled = os.path.abspath(
            os.path.join(
                os.path.dirname(__file__),
                "..",
                "video_toolkit",
                "ffmpeg",
                "ffmpeg.exe",
            )
        )
        localappdata = os.environ.get("LOCALAPPDATA", "")
        winget_matches = glob.glob(
            os.path.join(
                localappdata,
                "Microsoft",
                "WinGet",
                "Packages",
                "Gyan.FFmpeg*",
                "**",
                "ffmpeg.exe",
            ),
            recursive=True,
        )
        candidates = [bundled, path] + winget_matches + [
            r"C:\Program Files\FFmpeg\bin\ffmpeg.exe",
            r"C:\ffmpeg\bin\ffmpeg.exe",
        ]
        for p in candidates:
            if p and os.path.exists(p) and ffmpeg_allowed_when_elevated(p):
                return p
        return None

    def select_files(self):
        files = filedialog.askopenfilenames(
            filetypes=[
                ("Video files", "*.mkv *.avi *.mp4 *.mov *.wmv"),
                ("All files", "*.*"),
            ]
        )
        for f in files:
            if f not in self.file_paths:
                self.file_paths.append(f)
                self.file_listbox.insert(tk.END, os.path.basename(f))

    def clear_list(self):
        self.file_paths.clear()
        self.file_listbox.delete(0, tk.END)

    def cancel_convert(self):
        self.cancel_flag = True
        self.status_label.config(text="Cancelling...")

    def start_convert(self):
        if self.converting:
            return
        if not self.file_paths:
            messagebox.showerror("Error", "Please select files first!")
            return
        if not self.ffmpeg_path:
            messagebox.showerror("Error", FFMPEG_MISSING)
            return

        self.converting = True
        self.cancel_flag = False
        self.convert_btn.config(state=tk.DISABLED)
        self.cancel_btn.config(state=tk.NORMAL)
        threading.Thread(target=self.convert, daemon=True).start()

    def convert(self):
        fmt = self.audio_format.get()
        total = len(self.file_paths)
        success_count = 0
        error_count = 0

        for i, file_path in enumerate(self.file_paths):
            if self.cancel_flag:
                break

            directory = os.path.dirname(file_path)
            filename = os.path.basename(file_path)
            name, ext = os.path.splitext(filename)
            output_path = os.path.join(directory, f"{fmt}_{name}{ext}")

            self.root.after(
                0,
                lambda idx=i, fn=filename: self.status_label.config(
                    text=f"Converting ({idx + 1}/{total}): {fn}"
                ),
            )

            try:
                process = subprocess.Popen(
                    [
                        self.ffmpeg_path,
                        "-i",
                        file_path,
                        "-c:v",
                        "copy",
                        "-c:a",
                        fmt,
                        "-b:a",
                        "640k",
                        output_path,
                        "-y",
                    ],
                    stderr=subprocess.PIPE,
                    universal_newlines=True,
                    startupinfo=STARTUPINFO,
                )

                duration = None
                for line in process.stderr:
                    if self.cancel_flag:
                        process.terminate()
                        break
                    if not duration:
                        match = re.search(r"Duration: (\d+):(\d+):(\d+)\.(\d+)", line)
                        if match:
                            h, m, s, ms = map(int, match.groups())
                            duration = h * 3600 + m * 60 + s + ms / 100
                    match = re.search(r"time=(\d+):(\d+):(\d+)\.(\d+)", line)
                    if match and duration:
                        h, m, s, ms = map(int, match.groups())
                        current = h * 3600 + m * 60 + s + ms / 100
                        file_progress = int((current / duration) * 100)
                        overall = int(((i * 100) + file_progress) / total)
                        self.root.after(
                            0, lambda p=overall: self.progress.config(value=p)
                        )

                process.wait()
                if process.returncode == 0:
                    success_count += 1
                else:
                    error_count += 1
            except Exception:
                error_count += 1

        self.root.after(0, lambda: self.progress.config(value=100))
        self.root.after(
            0,
            lambda: self.status_label.config(
                text="Cancelled" if self.cancel_flag else "Done!"
            ),
        )
        self.root.after(
            0,
            lambda: messagebox.showinfo(
                "Complete",
                f"Finished!\nSuccess: {success_count}\nErrors: {error_count}",
            ),
        )
        self.converting = False
        self.root.after(0, lambda: self.convert_btn.config(state=tk.NORMAL))
        self.root.after(0, lambda: self.cancel_btn.config(state=tk.DISABLED))


if __name__ == "__main__":
    try:
        ctypes.windll.shcore.SetProcessDpiAwareness(2)
    except Exception:
        try:
            ctypes.windll.user32.SetProcessDPIAware()
        except Exception:
            pass

    root = tk.Tk()
    app = DTStoAC3Converter(root)
    root.mainloop()
