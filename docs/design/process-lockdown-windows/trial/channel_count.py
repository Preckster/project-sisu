# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Count the channels that each content process asks the first process for (issue #272).

A RECORD. Nothing in the automated checks runs this. It is the script that the job `engine` of
`trial/no-named-pipes.yml` ran on a scratch branch, in its version `counting`
(docs/design/process-lockdown-windows.md, section 5.12). It is run from the root of the checkout, on Windows.

* `patch <checkout of the fork>`: change a copy of our fork of ipc-channel so that the first process writes a line to
  the file that the environment variable `PRECK_TRIAL_CHANNEL_COUNT` names, each time one of its children asks for a
  channel; and make the root `Cargo.toml` take ipc-channel from that copy. The line says which first process, which
  child (by the number of its handle in the first process), how many requests of each kind that child has made so far,
  and how long it has been served. This is for a count and for nothing else: the code that is merged writes nothing.
* `report <name> <file>`: read such a file and print, for each child, its last line, and what all of them come to.
"""

import pathlib
import re
import statistics
import sys

BROKER = pathlib.Path("src/platform/windows/broker.rs")
MANIFEST = pathlib.Path("Cargo.toml")
VARIABLE = "PRECK_TRIAL_CHANNEL_COUNT"

SERVE = "fn serve_child(pipe: &WinHandle, process: &WinHandle) {\n    while let Ok(request) = read_frame(pipe) {\n"
SERVE_AND_COUNT = (
    "fn trial_note(process: &WinHandle, counts: &[u64; 4], started: std::time::Instant) {\n"
    "    use std::io::Write;\n"
    f'    let Some(path) = std::env::var_os("{VARIABLE}") else {{\n'
    "        return;\n"
    "    };\n"
    "    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {\n"
    "        let _ = writeln!(\n"
    "            file,\n"
    '            "channel-count|{}|{}|{}|{}|{}|{}",\n'
    "            std::process::id(),\n"
    "            process.as_raw().0 as usize,\n"
    "            counts[1],\n"
    "            counts[2],\n"
    "            counts[3],\n"
    "            started.elapsed().as_millis()\n"
    "        );\n"
    "    }\n"
    "}\n"
    "\n"
    "fn serve_child(pipe: &WinHandle, process: &WinHandle) {\n"
    "    let mut counts = [0u64; 4];\n"
    "    let started = std::time::Instant::now();\n"
    "    while let Ok(request) = read_frame(pipe) {\n"
    "        if let Some(&op) = request.first() {\n"
    "            if (1..=3).contains(&op) {\n"
    "                counts[op as usize] += 1;\n"
    "            }\n"
    "            if op == OP_CHANNELS {\n"
    "                trial_note(process, &counts, started);\n"
    "            }\n"
    "        }\n"
)
PIN = re.compile(r'^ipc-channel = \{ git = "https://github\.com/Preckster/ipc-channel", rev = "[0-9a-f]{40}" \}$', re.M)


def read(path: pathlib.Path) -> str:
    return path.read_bytes().decode("utf-8").replace("\r\n", "\n")


def patch(fork: pathlib.Path) -> int:
    broker = fork / BROKER
    text = read(broker)
    if text.count(SERVE) != 1:
        print(f"SETUP ERROR: {text.count(SERVE)} matches of the head of serve_child in {broker}")
        return 2
    broker.write_bytes(text.replace(SERVE, SERVE_AND_COUNT).encode("utf-8"))

    manifest = read(MANIFEST)
    if len(PIN.findall(manifest)) != 1:
        print(f"SETUP ERROR: {len(PIN.findall(manifest))} lines in {MANIFEST} that pin the fork")
        return 2
    MANIFEST.write_bytes(PIN.sub(f'ipc-channel = {{ path = "{fork.as_posix()}" }}', manifest).encode("utf-8"))
    print(f"the first process of this build counts the channels of its children, into the file that {VARIABLE} names")
    return 0


def report(name: str, path: pathlib.Path) -> int:
    if not path.exists():
        print(f"engine-count|{name}|no file: no child asked for a channel")
        return 0
    last = {}
    first_second = {}
    # A first process gives the handle of a child that has ended to a later child. A count that starts again under
    # the same number is the next child's.
    which = {}
    before = {}
    for line in read(path).splitlines():
        fields = line.split("|")
        if len(fields) != 7 or fields[0] != "channel-count":
            continue
        first_process, handle, deposits, redeems, channels, milliseconds = (int(field) for field in fields[1:])
        if channels <= before.get((first_process, handle), 0):
            which[(first_process, handle)] = which.get((first_process, handle), 0) + 1
        before[(first_process, handle)] = channels
        child = (first_process, handle, which.get((first_process, handle), 0))
        last[child] = (channels, deposits, redeems, milliseconds)
        if milliseconds <= 1000:
            first_second[child] = channels
    for child, (channels, deposits, redeems, milliseconds) in last.items():
        print(
            f"engine-count|{name}|first process {child[0]}, child {child[1]}.{child[2]}|channels asked for: {channels}"
            f"|in its first second: {first_second.get(child, 0)}"
            f"|by then, messages with handles sent: {deposits}, received: {redeems}"
            f"|the last request came {milliseconds} ms after the child was served"
        )
    counts = sorted(channels for channels, _, _, _ in last.values())
    if counts:
        print(
            f"engine-count-summary|{name}|content processes: {len(counts)}|first processes: "
            f"{len({child[0] for child in last})}|channels asked for, least: {counts[0]}, "
            f"median: {statistics.median(counts):g}, most: {counts[-1]}, together: {sum(counts)}"
        )
    else:
        print(f"engine-count-summary|{name}|content processes: 0")
    return 0


def main() -> int:
    if len(sys.argv) == 3 and sys.argv[1] == "patch":
        return patch(pathlib.Path(sys.argv[2]).resolve())
    if len(sys.argv) == 4 and sys.argv[1] == "report":
        return report(sys.argv[2], pathlib.Path(sys.argv[3]))
    print("usage: channel_count.py patch <checkout of the fork> | report <name> <file>")
    return 2


if __name__ == "__main__":
    sys.exit(main())
