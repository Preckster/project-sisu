# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Walk through the browser window with a real pointer and keyboard, and keep a record of it.

Usage (in a virtual display, from the root of a built checkout):

    xvfb-run -a -s "-screen 0 1280x1024x24" python3 walk.py STEPS OUT_FOLDER

STEPS is a text file with one step to a line:

    start [OPTIONS...]    start the window with these options and wait for it
    shot NAME             keep a picture of the whole screen as OUT_FOLDER/NAME.png
    crop NAME X Y W H     keep a picture of that part of the screen only
    key KEYS...           press keys, as xdotool names them: Tab, Return, ctrl+t, ctrl+comma
    type TEXT             type the rest of the line
    click X Y             move the pointer there and press the left button
    wobble X Y            as click, but the pointer moves 2 pixels to the right while the button is
                          down, and the whole is done within a few thousandths of a second
    drag X Y X2 Y2        press the left button there, move the pointer in steps to the second
                          place, and let go
    scroll X Y N          move the pointer there and turn the wheel N notches down (up if N < 0)
    hover X Y SECONDS     move the pointer there and leave it for that long, as for a tooltip to show
    wait SECONDS          do nothing for that long
    stop                  close the window (also done at the end)

In a line, `$OUT` stands for OUT_FOLDER, `$KIT` for the folder `kit` beside the folder of this
script, or beside the script itself, and `$TMP` for a new temporary folder that is removed at the
end (for a profile: what a profile holds is not part of the record). A line that starts with `#` is
a remark. The program is `target/debug/preck-shell`, or what the variable `SHELL_PROGRAM` names.

Every step is printed with the title the window had after it, so the output is itself a record of
what happened: the title is the title of the page that is shown. The whole walk ends after
`WALK_SECONDS` seconds (default 240), whatever happens, so that the window never stays open.
"""

import os
import pathlib
import shlex
import shutil
import signal
import subprocess
import sys
import tempfile
import time

HERE = pathlib.Path(__file__).resolve().parent
KIT = HERE / "kit" if (HERE / "kit").is_dir() else HERE.parent / "kit"
PROGRAM = os.environ.get("SHELL_PROGRAM", "target/debug/preck-shell")
LIMIT = int(os.environ.get("WALK_SECONDS", "240"))


def run(*args: str) -> str:
    return subprocess.run(args, capture_output=True, text=True).stdout.strip()


class Walk:
    def __init__(self, out: pathlib.Path) -> None:
        self.out = out
        self.child: subprocess.Popen | None = None
        self.window: str | None = None
        self.tmp = pathlib.Path(tempfile.mkdtemp(prefix="walk-"))

    def start(self, options: list[str]) -> None:
        self.stop()
        self.child = subprocess.Popen([PROGRAM, *options], stdout=subprocess.DEVNULL, stderr=subprocess.STDOUT)
        deadline = time.time() + 60
        while time.time() < deadline:
            found = run("xdotool", "search", "--onlyvisible", "--pid", str(self.child.pid))
            if found:
                self.window = found.splitlines()[-1]
                break
            if self.child.poll() is not None:
                sys.exit(f"the program ended with status {self.child.returncode} before it opened a window")
            time.sleep(0.5)
        else:
            sys.exit("no window after 60 seconds")
        run("xdotool", "windowfocus", self.window)
        time.sleep(2)

    def stop(self) -> None:
        if self.child and self.child.poll() is None:
            self.child.send_signal(signal.SIGTERM)
            try:
                self.child.wait(timeout=10)
            except subprocess.TimeoutExpired:
                self.child.kill()
        self.child = None

    def end(self) -> None:
        self.stop()
        shutil.rmtree(self.tmp, ignore_errors=True)

    def title(self) -> str:
        return run("xdotool", "getwindowname", self.window) if self.window and self.child else ""

    def step(self, line: str) -> None:
        word, _, rest = line.partition(" ")
        shown = rest
        rest = rest.replace("$OUT", str(self.out)).replace("$KIT", str(KIT)).replace("$TMP", str(self.tmp))
        if word == "start":
            self.start(shlex.split(rest))
        elif word == "shot":
            time.sleep(0.7)
            run("scrot", "--overwrite", str(self.out / f"{rest.strip()}.png"))
        elif word == "crop":
            name, x, y, w, h = rest.split()
            time.sleep(0.7)
            run("scrot", "--overwrite", "-a", f"{x},{y},{w},{h}", str(self.out / f"{name}.png"))
        elif word == "key":
            for keys in rest.split():
                run("xdotool", "key", "--clearmodifiers", keys)
                time.sleep(0.25)
        elif word == "type":
            run("xdotool", "type", "--delay", "25", rest)
        elif word == "click":
            x, y = rest.split()
            run("xdotool", "mousemove", x, y)
            time.sleep(0.2)
            run("xdotool", "click", "1")
        elif word == "wobble":
            x, y = rest.split()
            run("xdotool", "mousemove", x, y)
            time.sleep(0.2)
            # One call of xdotool: the press, a small move and the release follow one another at once.
            run("xdotool", "mousedown", "1", "mousemove_relative", "--", "2", "0", "mouseup", "1")
        elif word == "drag":
            x, y, x2, y2 = (int(n) for n in rest.split())
            run("xdotool", "mousemove", str(x), str(y))
            time.sleep(0.2)
            run("xdotool", "mousedown", "1")
            time.sleep(0.2)
            for i in range(1, 11):
                run("xdotool", "mousemove", str(x + (x2 - x) * i // 10), str(y + (y2 - y) * i // 10))
                time.sleep(0.05)
            time.sleep(0.2)
            run("xdotool", "mouseup", "1")
        elif word == "scroll":
            x, y, n = rest.split()
            run("xdotool", "mousemove", x, y)
            time.sleep(0.2)
            button = "5" if int(n) > 0 else "4"
            run("xdotool", "click", "--repeat", str(abs(int(n))), "--delay", "60", button)
        elif word == "hover":
            x, y, seconds = rest.split()
            run("xdotool", "mousemove", x, y)
            time.sleep(0.2)
            run("xdotool", "mousemove_relative", "--", "1", "0")
            time.sleep(float(seconds))
        elif word == "wait":
            time.sleep(float(rest))
        elif word == "stop":
            self.stop()
        else:
            sys.exit(f"not a step: {line}")
        time.sleep(0.3)
        print(f"{word} {shown}".rstrip() + f"    [{self.title()}]", flush=True)


def main() -> None:
    steps = pathlib.Path(sys.argv[1]).read_text(encoding="utf-8").splitlines()
    out = pathlib.Path(sys.argv[2]).resolve()
    out.mkdir(parents=True, exist_ok=True)
    walk = Walk(out)

    def too_long(*_: object) -> None:
        walk.end()
        sys.exit(f"the walk was ended after {LIMIT} seconds")

    signal.signal(signal.SIGALRM, too_long)
    signal.alarm(LIMIT)
    try:
        for line in steps:
            line = line.strip()
            if line and not line.startswith("#"):
                walk.step(line)
    finally:
        walk.end()


if __name__ == "__main__":
    main()
