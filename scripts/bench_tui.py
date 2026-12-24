"""Run from the repository root after cargo build --release. Unix PTY, demo only."""
import fcntl
import os
import pty
import select
import struct
import subprocess
import termios
import time

KEYS = [(b"x", b"x_"), (b"y", b"y_"), (b"\x0b", b"> Search"),
        (b"\x1b[B", b"> Calendar"), (b"\x1b[A", b"> New chat")]
KEYS += [(bytes([k]), bytes([k]) + b"_") for k in b"lanes"]


def receive(fd, token):
    data = b""
    while token not in data:
        if not select.select([fd], [], [], 2)[0]:
            raise TimeoutError(token)
        data += os.read(fd, 65536)
    return data


def trial(width, height, motion):
    master, slave = pty.openpty()
    saved = termios.tcgetattr(slave)
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", height, width, 0, 0))
    args = ["target/release/scholar", "--demo"]
    if not motion:
        args.append("--no-anim")
    env = {"PATH": "/usr/bin:/bin", "TERM": "xterm-256color",
           "COLORTERM": "truecolor", "LANG": "en_US.UTF-8"}
    start = time.perf_counter()
    with subprocess.Popen(args, stdin=slave, stdout=slave, stderr=slave, env=env) as proc:
        try:
            data = receive(master, b"\x1b[?25h")
            launch = time.perf_counter() - start
            assert b"Quit" in data and b"ScholarCal" in data
            # First edit just after the source animation's first tick cancels playback.
            time.sleep(.052)
            timings = []
            for key, marker in KEYS:
                start = time.perf_counter()
                os.write(master, key)
                receive(master, marker)
                timings.append(time.perf_counter() - start)
            os.write(master, b"\x03")
            receive(master, b"\x1b[?1049l")
            assert proc.wait(timeout=1) == 0 and termios.tcgetattr(slave) == saved
            return launch, timings
        finally:
            if proc.poll() is None:
                proc.kill()
            os.close(master)
            os.close(slave)


def stats(times):
    ms = sorted(t * 1000 for t in times)
    return [round(ms[len(ms) * p // 100 - 1], 3) for p in (50, 95, 100)]


if __name__ == "__main__":
    for w, h in [(80, 24), (160, 45)]:
        for on in [True, False]:
            launches, inputs = zip(*(trial(w, h, on) for _ in range(100)))
            print(w, h, on, "first", round(launches[0]*1000, 3),
                  "launch", stats(launches), "edit", stats([v[0] for v in inputs]),
                  "mixed", stats(sum(inputs, [])), flush=True)
