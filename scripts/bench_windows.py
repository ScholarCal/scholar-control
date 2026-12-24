"""Time actual demo frames on Windows with pywinpty and ConPTY.
Run with the path to a release scholar.exe and optional launch count (default 100).
The child only receives terminal and system paths. It cannot contact any service.
"""
import os
import sys
import time
from pathlib import Path

from winpty import Backend, PTY

KEYS = [("x", "x_"), ("y", "y_"), ("\x0b", "New chat"),
        ("\x1b[B", "> Calendar"), ("\x1b[A", "> New chat")]
KEYS += [(k, k + "_") for k in "lanes"]


def trial(binary, width, height, motion):
    env = {k: os.environ[k] for k in (
        "SystemRoot", "SystemDrive", "TEMP", "TMP", "Path", "ComSpec",
        "USERPROFILE") if k in os.environ}
    env.update(COLORTERM="truecolor", TERM="xterm-256color")
    # Read ConPTY directly. PtyProcess adds a proxy thread and a TCP hop.
    cmdline = " --demo" + ("" if motion else " --no-anim")
    block = "".join(f"{k}={v}\0" for k, v in env.items())
    proc = PTY(width, height, backend=Backend.ConPTY)

    def until(marker):
        data = ""
        end = time.perf_counter() + 4
        while marker not in data:
            chunk = proc.read()
            if not chunk:
                if time.perf_counter() > end:
                    raise TimeoutError(marker, data[-240:])
                time.sleep(.0001)
            data += chunk
        return time.perf_counter(), data

    start = time.perf_counter()
    proc.spawn(str(binary), cmdline=cmdline, env=block)
    try:
        received, data = until("Quit")
        assert "ScholarCal" in data and "[demo]" in data
        launch = received - start
        if motion:
            time.sleep(.052)
        timings = []
        for key, marker in KEYS:
            start = time.perf_counter()
            proc.write(key)
            received, _ = until(marker)
            timings.append(received - start)
        return launch, timings
    finally:
        if proc.isalive():
            proc.write("\x03")
            end = time.perf_counter() + 1
            while proc.isalive() and time.perf_counter() < end:
                proc.read()
                time.sleep(.001)
            assert not proc.isalive() and proc.get_exitstatus() == 0


def stats(values):
    ms = sorted(v * 1000 for v in values)
    return [round(ms[max(0, len(ms) * p // 100 - 1)], 3) for p in (50, 95, 100)]


if __name__ == "__main__":
    exe = Path(sys.argv[1]).resolve(strict=True)
    count = int(sys.argv[2]) if len(sys.argv) > 2 else 100
    for w, h in [(80, 24), (160, 45)]:
        for animated in [True, False]:
            times = [trial(exe, w, h, animated) for _ in range(count)]
            print(w, h, "motion", animated, "first", round(times[0][0] * 1000, 3),
                  "launch", stats([t for t, _ in times]),
                  "mixed", stats([k for _, keys in times for k in keys]), flush=True)
