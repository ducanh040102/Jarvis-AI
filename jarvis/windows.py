import json
import os
import subprocess
import sys
from pathlib import Path

import psutil


def set_volume(percent: int, app: str | None = None) -> dict:
    from pycaw.pycaw import AudioUtilities

    scalar = percent / 100
    if app is None:
        AudioUtilities.GetSpeakers().EndpointVolume.SetMasterVolumeLevelScalar(
            scalar, None
        )
        return {"percent": percent}

    sessions = []
    for session in AudioUtilities.GetAllSessions():
        try:
            process = session.Process
            if process and process.name().casefold() == app:
                sessions.append(session.SimpleAudioVolume)
        except (psutil.NoSuchProcess, psutil.AccessDenied):
            continue
    if not sessions:
        raise ValueError(f"Không tìm thấy phiên âm thanh của {app}.")
    for volume in sessions:
        volume.SetMasterVolume(scalar, None)
    return {"app": app, "percent": percent, "sessions": len(sessions)}


def launch_or_focus_app(app: str, executable: str) -> dict:
    import win32con
    import win32gui
    import win32process

    path = Path(executable)
    if not path.is_file():
        raise ValueError(f"Không tìm thấy tệp thực thi cho {app}.")

    windows = []

    def collect(hwnd, _):
        if win32gui.IsWindowVisible(hwnd) and win32gui.GetWindowText(hwnd):
            _, pid = win32process.GetWindowThreadProcessId(hwnd)
            try:
                if os.path.normcase(psutil.Process(pid).exe()) == os.path.normcase(
                    executable
                ):
                    windows.append(hwnd)
            except (psutil.NoSuchProcess, psutil.AccessDenied):
                pass
        return True

    win32gui.EnumWindows(collect, None)
    if windows:
        hwnd = windows[0]
        if win32gui.IsIconic(hwnd):
            win32gui.ShowWindow(hwnd, win32con.SW_RESTORE)
        if win32gui.GetForegroundWindow() != hwnd:
            win32gui.SetForegroundWindow(hwnd)
        if win32gui.GetForegroundWindow() != hwnd:
            raise ValueError(f"Windows không đưa được {app} lên trước.")
        return {"app": app, "action": "focused"}

    subprocess.Popen(
        [executable],
        cwd=path.parent,
        stdin=subprocess.DEVNULL,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    return {"app": app, "action": "launched"}


def get_hardware_status() -> dict:
    cpu = psutil.cpu_percent(interval=0.2)
    memory = psutil.virtual_memory()
    disk = psutil.disk_usage(Path.home().anchor)
    return {
        "cpu_percent": cpu,
        "memory_percent": memory.percent,
        "memory_total_bytes": memory.total,
        "disk_percent": disk.percent,
        "disk_free_bytes": disk.free,
    }


def open_url(url: str) -> dict:
    os.startfile(url)
    return {"url": url, "action": "opened"}


OPERATIONS = {
    "set_volume": set_volume,
    "launch_or_focus_app": launch_or_focus_app,
    "get_hardware_status": get_hardware_status,
    "open_url": open_url,
}


if __name__ == "__main__":
    name, arguments = json.load(sys.stdin.buffer)
    try:
        result = {"result": OPERATIONS[name](**arguments)}
    except ValueError as exc:
        result = {"error": str(exc)}
    print(json.dumps(result))
