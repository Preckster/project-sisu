# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Broken versions of the start of a child on Windows (issue #271), each of which a test has to fail on.

A RECORD. Nothing in the automated checks runs this. It is the script that the jobs `fork` and `broken` of
`trial/first-channel.yml` ran on a scratch branch (docs/design/process-lockdown-windows.md, section 5.11). To run it
again, see the head of that file; it is run from the root of the checkout, on Windows.

Since issue #271 the launcher makes the channel on which a child is told things, and the child inherits its receiving
end, so that a child makes no channel in order to start. There are two halves, and each is broken here on purpose:

* `fork <checkout of the fork>`: the topic `receiver-handle` of our fork of ipc-channel, which lets a receiving end be
  a handle that a child inherits. The fork's tests are run as they are, and then on each broken version of
  `src/platform/windows/broker.rs`; each names the tests that have to fail, and no other test of the topic may.
* `probe`: `preck/process`. The probe (`cargo test -p preck-process --test windows_lockdown`) is run on the code as it
  is and on each broken version. What is not as required of the start is printed by the probe on a line that begins
  `probe-requirement|the start|`; each broken version names texts that have to be in such lines, and whether lines
  about anything else may come.

If a replacement no longer matches the code exactly once, the script stops and says so: the list has to follow the
code. The output of each run goes to a file and not to a pipe: a broken version can leave a child behind, which would
hold a pipe open after the test has ended.
"""

import pathlib
import re
import subprocess
import sys

FIRST_CHANNEL = pathlib.Path("preck/process/src/first_channel.rs")
LAUNCHER = pathlib.Path("preck/process/src/launcher.rs")
CHILD = pathlib.Path("preck/process/test-support/windows_lockdown_child.rs")
OUTPUT = pathlib.Path("target/broken-version-output.txt")

RESTRICTED = "under `restricted`"
WITHOUT_THE_TOKEN = "under `lockdown, step 2 without the starting token`"
STARTS = "the start|the launcher starts the child|"
TOKEN_AT_STEP_TWO = "the start|the start: the thread's own token when step 2 was done|"

# The child makes the channel of step 2 itself and sends its sending end, as before issue #271, and the launcher takes
# the one that the child sends.
THE_CHILD_MAKES_THE_CHANNEL = [
    (
        FIRST_CHANNEL,
        "        Ok(Ends {\n"
        "            to_launcher: IpcSender::from(own(reports)?),\n"
        "            from_launcher: IpcReceiver::from(own(hears)?),\n"
        "            for_launcher: None,\n"
        "        })\n",
        "        let _inherited: IpcReceiver<ToChild<P>> = IpcReceiver::from(own(hears)?);\n"
        "        let (for_launcher, from_launcher) = ipc::channel::<ToChild<P>>()?;\n"
        "        Ok(Ends {\n"
        "            to_launcher: IpcSender::from(own(reports)?),\n"
        "            from_launcher,\n"
        "            for_launcher: Some(for_launcher),\n"
        "        })\n",
    ),
    (
        LAUNCHER,
        "                        (Some(sender), None) | (None, Some(sender)) => Ok((from_child, sender)),\n",
        "                        (_, Some(sender)) | (Some(sender), None) => Ok((from_child, sender)),\n",
    ),
]

# The launcher makes the channel, and the child's end of it is not among the handles that the child inherits: the
# number on the command line is the number of nothing.
THE_CHILD_DOES_NOT_INHERIT_IT = [
    (
        FIRST_CHANNEL,
        "                for_child: vec![reports, hears],\n",
        "                for_child: vec![reports],\n",
    ),
]

# The probe's own child, told to do step 2 without the starting token, leaves the token on its thread.
THE_PROBE_KEEPS_THE_TOKEN = [
    (
        CHILD,
        "            let token = OwnedHandle::from_raw_handle(token);\n"
        "            if RevertToSelf() == 0 {\n"
        "                return last_error();\n"
        "            }\n"
        "            Ok(token)\n",
        "            let token = OwnedHandle::from_raw_handle(token);\n            Ok(token)\n",
    ),
]

# Each broken version of `preck/process`: its name, its replacements, the texts that have to be in lines of
# `probe-requirement|`, and whether those lines may be about something else than the start as well.
BROKEN = [
    ("restored", [], [], False),
    (
        "the child makes the channel of step 2 itself, as before issue #271",
        THE_CHILD_MAKES_THE_CHANNEL,
        [STARTS + RESTRICTED, STARTS + WITHOUT_THE_TOKEN],
        False,
    ),
    (
        "the child does not inherit its end of the channel that the launcher made",
        THE_CHILD_DOES_NOT_INHERIT_IT,
        [STARTS + RESTRICTED, STARTS + WITHOUT_THE_TOKEN],
        True,
    ),
    (
        "the probe's child does step 2 with the starting token still on its thread",
        THE_PROBE_KEEPS_THE_TOKEN,
        [TOKEN_AT_STEP_TWO + WITHOUT_THE_TOKEN],
        False,
    ),
]

# The fork. The tests of the topic, and each broken version of the conversion with the tests that have to fail.
BROKER = pathlib.Path("src/platform/windows/broker.rs")
SURVIVES = "a_receiving_end_survives_being_a_handle"
WAITED = "a_receiving_end_that_waited_for_nothing_becomes_a_handle"
HOLDS_BYTES = "a_receiving_end_that_holds_bytes_does_not_become_a_handle"
INHERITED = "cross_process_receiving_end_as_an_inherited_handle"
TESTS_OF_THE_TOPIC = [SURVIVES, WAITED, HOLDS_BYTES, INHERITED]
QUESTION = "        if !receiver.prepare_for_transfer().map_err(io::Error::from)? {\n"
BROKEN_FORK = [
    (
        "a receiving end that holds bytes becomes a handle, and the bytes stay behind",
        [
            (
                BROKER,
                QUESTION,
                "        if { receiver.prepare_for_transfer().map_err(io::Error::from)?; false } {\n",
            )
        ],
        [HOLDS_BYTES],
    ),
    (
        "a read that waits is not given up before the handle is taken",
        [(BROKER, QUESTION, "        if !receiver.reader.borrow().read_buf.is_empty() {\n")],
        [WAITED],
    ),
]


def read(path: pathlib.Path) -> str:
    return path.read_bytes().decode("utf-8").replace("\r\n", "\n")


def replace(root: pathlib.Path, edits: list) -> dict | None:
    """Make the replacements, and return what the files held before; nothing, if one does not match once."""
    originals = {}
    for path, old, new in edits:
        path = root / path
        current = read(path)
        count = current.count(old)
        if count != 1:
            print(f"SETUP ERROR: {count} matches in {path} of {old[:70]!r}")
            restore(originals)
            return None
        originals.setdefault(path, path.read_bytes())
        path.write_bytes(current.replace(old, new).encode("utf-8"))
    return originals


def restore(originals: dict) -> None:
    for path, content in originals.items():
        path.write_bytes(content)


def run(command: list, limit: int, left_behind: str) -> tuple[str, str]:
    """Run a command with its output in a file, and return how it ended and what it printed."""
    OUTPUT.parent.mkdir(parents=True, exist_ok=True)
    with OUTPUT.open("w", encoding="utf-8") as output:
        process = subprocess.Popen(command, stdout=output, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL)
        try:
            ended = f"exit {process.wait(timeout=limit)}"
        except subprocess.TimeoutExpired:
            subprocess.run(["taskkill", "/F", "/T", "/PID", str(process.pid)], capture_output=True, check=False)
            process.wait()
            ended = f"ended by this script after {limit} s"
    # What a broken version left behind.
    subprocess.run(["taskkill", "/F", "/IM", left_behind], capture_output=True, check=False)
    return ended, OUTPUT.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n")


def probe() -> int:
    summary = []
    wrong = []
    command = ["cargo", "test", "--locked", "-p", "preck-process", "--test", "windows_lockdown", "--"]
    command += ["--nocapture", "--test-threads=1"]
    for name, edits, expected, others_may_come in BROKEN:
        originals = replace(pathlib.Path("."), edits)
        if originals is None:
            return 2
        print(f"===== {name}", flush=True)
        ended, out = run(command, 1500, "preck-process-windows-lockdown-child.exe")
        restore(originals)

        lines = out.splitlines()
        required = [line[line.index("probe-requirement|") :] for line in lines if "probe-requirement|" in line]
        for line in required:
            print("   ", line[:400])
        for line in lines:
            if (line.startswith("test ") and ("FAILED" in line or " ok" in line)) or "test result" in line:
                print("   ", line[:400])
            elif line.startswith("error"):
                print("   ", line[:400])
            # What the two children of issue #271 said of the start.
            elif "probe|launcher|restricted|the launcher starts the child" in line or (
                "probe|launcher|lockdown, step 2 without the starting token|" in line
                and ("the launcher starts the child" in line or "|the start: " in line)
            ):
                print("   ", line[line.index("probe|") :][:400])

        about = sorted({line.split("|")[1] for line in required})
        if not expected:
            as_expected = ended == "exit 0" and not required
        else:
            as_expected = (
                ended != "exit 0"
                and all(any(text in line for line in required) for text in expected)
                and (others_may_come or about == ["the start"])
            )
        row = f"broken|{name}|{ended}|lines about: {', '.join(about) or 'nothing'}|as expected: {as_expected}"
        summary.append(row)
        if not as_expected:
            wrong.append(name)
    print("===== summary")
    for row in summary:
        print(row)
    if wrong:
        print(f"NOT AS EXPECTED: {wrong}")
        return 1
    print("the probe passes on the code as it is, and fails on every broken version, each on the start")
    return 0


def failed_tests(out: str) -> list:
    return sorted(
        name for name in TESTS_OF_THE_TOPIC if re.search(rf"^test \S*::{name} \.\.\. FAILED$", out, re.MULTILINE)
    )


def fork(checkout: pathlib.Path) -> int:
    manifest = str(checkout / "Cargo.toml")
    wrong = []
    summary = []

    print("===== the fork's tests, as they are", flush=True)
    ended, out = run(["cargo", "test", "--locked", "--manifest-path", manifest], 1500, "ipc_channel-*")
    for line in out.splitlines():
        if line.startswith("test result") or "FAILED" in line or "receiving_end" in line:
            print("   ", line[:300])
    passed = [name for name in TESTS_OF_THE_TOPIC if re.search(rf"^test \S*::{name} \.\.\. ok$", out, re.MULTILINE)]
    as_expected = ended == "exit 0" and passed == TESTS_OF_THE_TOPIC
    summary.append(f"fork|as it is|{ended}|passed: {', '.join(passed)}|as expected: {as_expected}")
    if not as_expected:
        wrong.append("as it is")

    command = ["cargo", "test", "--locked", "--manifest-path", manifest, "--lib", "--", "receiving_end"]
    for name, edits, must_fail in BROKEN_FORK:
        originals = replace(checkout, edits)
        if originals is None:
            return 2
        print(f"===== {name}", flush=True)
        ended, out = run(command, 900, "ipc_channel-*")
        restore(originals)
        for line in out.splitlines():
            if re.search(r"^test \S+ \.\.\. \w+$|^test result|^error", line):
                print("   ", line[:300])
        failed = failed_tests(out)
        as_expected = ended != "exit 0" and failed == sorted(must_fail) and "could not compile" not in out
        summary.append(f"fork|{name}|{ended}|failed: {', '.join(failed) or 'nothing'}|as expected: {as_expected}")
        if not as_expected:
            wrong.append(name)
    print("===== summary")
    for row in summary:
        print(row)
    if wrong:
        print(f"NOT AS EXPECTED: {wrong}")
        return 1
    print("the fork's tests pass on the code as it is, and each broken version fails the tests that it names")
    return 0


def main() -> int:
    if len(sys.argv) == 3 and sys.argv[1] == "fork":
        return fork(pathlib.Path(sys.argv[2]).resolve())
    if len(sys.argv) == 2 and sys.argv[1] == "probe":
        return probe()
    print("usage: first_channel_broken.py fork <checkout of the fork> | probe")
    return 2


if __name__ == "__main__":
    sys.exit(main())
