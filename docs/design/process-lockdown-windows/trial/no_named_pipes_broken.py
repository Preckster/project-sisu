# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Broken versions of the channels of a child on Windows (issue #272), each of which a test has to fail on.

A RECORD. Nothing in the automated checks runs this. It is the script that the jobs `fork` and `broken` of
`trial/no-named-pipes.yml` ran on a scratch branch (docs/design/process-lockdown-windows.md, section 5.12). To run it
again, see the head of that file; it is run from the root of the checkout, on Windows, with a checkout of our fork of
ipc-channel at the pinned commit beside it.

Since issue #272 a child asks the first process for every channel that it makes, and the first process makes the pipe,
puts both ends into the child and keeps neither. The change is the topic `child-channel` of the fork; `preck/process`
has the probe and the tests that show it. Both are broken here on purpose:

* `fork <checkout of the fork>`: the fork's tests are run as they are, and then the tests of the topic on each broken
  version of the fork; each names the tests that have to fail, and no other test of the topic may.
* `probe <checkout of the fork>`: tests of `preck/process` are run on the code as it is, and on each broken version:
  of the fork, which is then put under `preck/process` as a copy (`--config patch...`), or of `preck/process` itself.
  Each names the test program that is run, and what has to show the fault: for the probe, texts that have to be in
  its lines `probe-requirement|`, and what those lines may be about; for the other test programs, the tests that have
  to fail.

If a replacement no longer matches the code exactly once, the script stops and says so: the list has to follow the
code. The output of each run goes to a file and not to a pipe: a broken version can leave a child behind, which would
hold a pipe open after the test has ended.
"""

import pathlib
import re
import subprocess
import sys

OUTPUT = pathlib.Path("target/broken-version-output.txt")
LOCK = pathlib.Path("Cargo.lock")
FORK_URL = "https://github.com/Preckster/ipc-channel"

# ---------------------------------------------------------------------------------------------------- the fork
BROKER = pathlib.Path("src/platform/windows/broker.rs")

NO_END_LEFT = "a_channel_that_was_asked_for_has_no_end_left_in_the_first_process"
CLOSES_WITH_SENDER = "a_channel_that_was_asked_for_closes_with_its_sending_end"
SEVERAL = "a_child_can_ask_for_several_channels_of_both_kinds_at_once"
TOO_MANY = "too_many_channels_at_once_are_refused_and_the_child_is_still_served"
NO_SUCH_KIND = "a_kind_of_channel_that_does_not_exist_ends_the_service"
ASKS = "cross_process_a_child_asks_for_every_channel"
SMALL = "a_small_message_to_a_child_that_was_killed_is_an_error"
SENDER_KILLED = "a_channel_whose_sender_was_killed_says_that_it_closed"
TESTS_OF_THE_TOPIC = [NO_END_LEFT, CLOSES_WITH_SENDER, SEVERAL, TOO_MANY, NO_SUCH_KIND, ASKS, SMALL, SENDER_KILLED]

IS_A_CHILD = "    let Some(control) = CONTROL.get() else {\n        MADE_HERE.fetch_add(1, Ordering::Relaxed);\n"
THE_RECEIVING_END = "        let receiving = receiver.reader.into_inner().handle.take();\n"

# A child makes its plain channels itself, a pipe with a name each, as before the topic.
PLAIN_CHANNELS_MADE_BY_THE_CHILD = [
    (
        BROKER,
        IS_A_CHILD,
        "    let Some(control) = CONTROL.get().filter(|_| for_a_large_message) else {\n"
        "        MADE_HERE.fetch_add(1, Ordering::Relaxed);\n",
    )
]
# A child makes the channel for the data of a large message itself.
LARGE_CHANNEL_MADE_BY_THE_CHILD = [
    (
        BROKER,
        IS_A_CHILD,
        "    let Some(control) = CONTROL.get().filter(|_| !for_a_large_message) else {\n"
        "        MADE_HERE.fetch_add(1, Ordering::Relaxed);\n",
    )
]
# The first process keeps a handle of its own to the receiving end of a channel that it made for a child.
THE_FIRST_PROCESS_KEEPS_THE_RECEIVING_END = [
    (BROKER, THE_RECEIVING_END, THE_RECEIVING_END + "        mem::forget(dup_handle(&receiving)?);\n")
]
# The same, of the sending end.
THE_FIRST_PROCESS_KEEPS_THE_SENDING_END = [
    (BROKER, THE_RECEIVING_END, THE_RECEIVING_END + "        mem::forget(dup_handle(&sending)?);\n")
]
# A request may ask for any number of channels.
NO_LIMIT_AT_ONCE = [
    (BROKER, "    if kinds.len() > MAX_CHANNELS_AT_ONCE {\n", "    if kinds.len() > usize::MAX - 1 {\n")
]
# A kind of channel that does not exist is taken for a plain one.
ANY_KIND = [
    (
        BROKER,
        "                    .all(|&kind| kind == CHANNEL_PLAIN || kind == CHANNEL_FOR_A_LARGE_MESSAGE) =>\n",
        "                    .all(|&kind| kind == CHANNEL_PLAIN || kind != CHANNEL_PLAIN) =>\n",
    )
]

# Each broken version of the fork: its name, its replacements, and the tests of the topic that have to fail.
BROKEN_FORK = [
    (
        "a child makes its channels itself, as before the topic",
        PLAIN_CHANNELS_MADE_BY_THE_CHILD,
        [ASKS, SMALL, SENDER_KILLED],
    ),
    ("a child makes the channel for the data of a large message itself", LARGE_CHANNEL_MADE_BY_THE_CHILD, [ASKS]),
    (
        "the first process keeps the receiving end of a channel that it made for a child",
        THE_FIRST_PROCESS_KEEPS_THE_RECEIVING_END,
        [NO_END_LEFT, SMALL],
    ),
    (
        "the first process keeps the sending end of a channel that it made for a child",
        THE_FIRST_PROCESS_KEEPS_THE_SENDING_END,
        [CLOSES_WITH_SENDER, SENDER_KILLED],
    ),
    ("a request may ask for any number of channels", NO_LIMIT_AT_ONCE, [TOO_MANY]),
    ("a kind of channel that does not exist is taken for a plain one", ANY_KIND, [NO_SUCH_KIND]),
]

# ---------------------------------------------------------------------------------------- preck/process
FIRST_CHANNEL = pathlib.Path("preck/process/src/first_channel.rs")
LAUNCHER = pathlib.Path("preck/process/src/launcher.rs")
CHILD_RS = pathlib.Path("preck/process/src/child.rs")
PROBES_CHILD = pathlib.Path("preck/process/test-support/windows_lockdown_child.rs")

PROBE = "windows_lockdown"
TOKEN = "windows_token"
UNIT = "the unit tests"

SMALL_THROUGH_THE_LAUNCHER = "a_small_message_to_a_child_that_is_killed_returns_an_error"
THE_LAUNCHERS_ENDS = "once_the_child_is_started_the_launcher_holds_neither_of_its_ends"

ASKED_FOR = "channels|make a channel (the first process is asked for it)|launcher, under `{}`"
MADE_ITSELF = "channels|channels that the child made itself, each a pipe with a name, in all|launcher, under `{}`"
SENT = "channels|handles from the child to the first process|launcher, under `{}`"
AT_STEP_TWO = "the start|the start: channels that the child had made when step 2 was done|under `{}` "
TOKEN_AT_STEP_TWO = "the start|the start: the thread's own token when step 2 was done|under `{}` "
WITHOUT_THE_TOKEN = "lockdown, step 2 without the starting token"
THE_SHAPE = "lockdown,untrusted,job,job-ui,policies,no-child,strict-handles"

TAKEN = "            let for_child = std::mem::take(&mut self.for_child);\n"
CONNECTED = "    send_to_launcher(&connection, FromChild::Connected(for_launcher))?;\n"

# The launcher keeps a handle of its own to the child's receiving end of the channel on which the child is told
# things; and the same of the child's sending end of the channel on which it reports.
THE_LAUNCHER_KEEPS_THE_RECEIVING_END = [
    (FIRST_CHANNEL, TAKEN, TAKEN + "            std::mem::forget(for_child[1].try_clone().unwrap());\n")
]
THE_LAUNCHER_KEEPS_THE_SENDING_END = [
    (FIRST_CHANNEL, TAKEN, TAKEN + "            std::mem::forget(for_child[0].try_clone().unwrap());\n")
]
# The child makes one channel more in step 2 of the start, and drops it.
A_CHANNEL_IN_STEP_TWO = [
    (CHILD_RS, CONNECTED, CONNECTED + "    drop(ipc_channel::ipc::channel::<u32>()?);\n"),
]
# The child makes the channel of step 2 itself and sends its sending end, as before issue #271, and the launcher takes
# the one that the child sends.
THE_CHILD_MAKES_THE_CHANNEL_OF_STEP_TWO = [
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
# The probe's own child, told to do step 2 without the starting token, leaves the token on its thread.
THE_PROBE_KEEPS_THE_TOKEN = [
    (
        PROBES_CHILD,
        "            let token = OwnedHandle::from_raw_handle(token);\n"
        "            if RevertToSelf() == 0 {\n"
        "                return last_error();\n"
        "            }\n"
        "            Ok(token)\n",
        "            let token = OwnedHandle::from_raw_handle(token);\n            Ok(token)\n",
    ),
]

# Each broken version: its name; whose code is broken (`fork`, `preck/process`, or nothing); its replacements; the test
# program that is run; and what has to show the fault. For the probe that is the texts that have to be in lines of
# `probe-requirement|` and what alone those lines may be about; for another test program, the tests that have to fail.
BROKEN = [
    ("restored", None, [], PROBE, ([], [])),
    ("restored", None, [], TOKEN, []),
    ("restored", None, [], UNIT, []),
    ("the fork as it is, as a copy beside the checkout", "fork", [], PROBE, ([], [])),
    (
        "the fork: a child makes its channels itself, as before the topic",
        "fork",
        PLAIN_CHANNELS_MADE_BY_THE_CHILD,
        PROBE,
        (
            [
                ASKED_FOR.format("restricted"),
                ASKED_FOR.format("lockdown"),
                ASKED_FOR.format(THE_SHAPE),
                ASKED_FOR.format(WITHOUT_THE_TOKEN),
                MADE_ITSELF.format("low"),
                MADE_ITSELF.format("--sandbox"),
            ],
            ["channels"],
        ),
    ),
    (
        "the fork: a child makes the channel for the data of a large message itself",
        "fork",
        LARGE_CHANNEL_MADE_BY_THE_CHILD,
        PROBE,
        (
            [SENT.format("restricted"), SENT.format("lockdown"), SENT.format(THE_SHAPE), MADE_ITSELF.format("low")],
            ["channels"],
        ),
    ),
    (
        "the fork: the first process keeps the receiving end of a channel that it made for a child",
        "fork",
        THE_FIRST_PROCESS_KEEPS_THE_RECEIVING_END,
        TOKEN,
        [SMALL_THROUGH_THE_LAUNCHER],
    ),
    (
        "preck/process: the launcher keeps the child's receiving end of the channel on which it is told things",
        "preck/process",
        THE_LAUNCHER_KEEPS_THE_RECEIVING_END,
        UNIT,
        [THE_LAUNCHERS_ENDS],
    ),
    (
        "preck/process: the launcher keeps the child's sending end of the channel on which it reports",
        "preck/process",
        THE_LAUNCHER_KEEPS_THE_SENDING_END,
        UNIT,
        [THE_LAUNCHERS_ENDS],
    ),
    (
        "preck/process: the child makes one channel more in step 2 of the start",
        "preck/process",
        A_CHANNEL_IN_STEP_TWO,
        PROBE,
        ([AT_STEP_TWO.format("restricted"), AT_STEP_TWO.format(WITHOUT_THE_TOKEN)], ["the start"]),
    ),
    (
        "preck/process: the child makes the channel of step 2 itself, as before issue #271",
        "preck/process",
        THE_CHILD_MAKES_THE_CHANNEL_OF_STEP_TWO,
        PROBE,
        ([AT_STEP_TWO.format("restricted"), AT_STEP_TWO.format(WITHOUT_THE_TOKEN)], ["the start"]),
    ),
    (
        "preck/process: the probe's child does step 2 with the starting token still on its thread",
        "preck/process",
        THE_PROBE_KEEPS_THE_TOKEN,
        PROBE,
        ([TOKEN_AT_STEP_TWO.format(WITHOUT_THE_TOKEN)], ["the start"]),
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


def run(command: list, limit: int, left_behind: list) -> tuple[str, str]:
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
    for image in left_behind:
        subprocess.run(["taskkill", "/F", "/IM", image], capture_output=True, check=False)
    return ended, OUTPUT.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n")


def failed_tests(out: str, names: list) -> list:
    return sorted(name for name in names if re.search(rf"^test \S*{name} \.\.\. FAILED$", out, re.MULTILINE))


def passed_tests(out: str, names: list) -> list:
    return [name for name in names if re.search(rf"^test \S*{name} \.\.\. ok$", out, re.MULTILINE)]


def command_for(target: str, fork_copy: pathlib.Path | None) -> list:
    command = ["cargo", "test", "-p", "preck-process"]
    if fork_copy is None:
        command.append("--locked")
    else:
        # A copy of the fork in the place of the pinned commit. The lock file names the commit, so this run
        # cannot be `--locked`; the script puts the lock file back afterwards.
        command += ["--config", f"patch.'{FORK_URL}'.ipc-channel.path='{fork_copy.as_posix()}'"]
    command += ["--lib"] if target == UNIT else ["--test", target]
    return command + ["--", "--nocapture", "--test-threads=1"]


def probe(fork: pathlib.Path) -> int:
    summary = []
    wrong = []
    lock = LOCK.read_bytes()
    left_behind = ["preck-process-windows-lockdown-child.exe", "preck-process-token-child.exe"]
    for name, whose, edits, target, expected in BROKEN:
        originals = replace(fork if whose == "fork" else pathlib.Path("."), edits)
        if originals is None:
            return 2
        print(f"===== {name} ({target})", flush=True)
        ended, out = run(command_for(target, fork if whose == "fork" else None), 1500, left_behind)
        restore(originals)
        LOCK.write_bytes(lock)

        lines = out.splitlines()
        required = [line[line.index("probe-requirement|") :] for line in lines if "probe-requirement|" in line]
        for line in required:
            print("   ", line[:400])
        for line in lines:
            if (line.startswith("test ") and ("FAILED" in line or line.endswith(" ok"))) or "test result" in line:
                print("   ", line[:400])
            elif line.startswith("error") or "panicked at" in line:
                print("   ", line[:400])

        if target == PROBE:
            texts, may_be_about = expected
            about = sorted({line.split("|")[1] for line in required})
            if not texts:
                as_expected = ended == "exit 0" and not required
            else:
                as_expected = (
                    ended != "exit 0"
                    and all(any(text in line for line in required) for text in texts)
                    and about == sorted(may_be_about)
                )
            shown = f"lines about: {', '.join(about) or 'nothing'}"
        else:
            # With `--nocapture` what a test prints stands between its name and how it ended, so the tests
            # that failed are read from the list that the test program prints at the end.
            failed = []
            if "\nfailures:\n" in out:
                for line in out.rsplit("\nfailures:\n", 1)[1].splitlines():
                    if not line.strip():
                        break
                    failed.append(line.strip().rsplit("::", 1)[-1])
            failed.sort()
            if not expected:
                as_expected = ended == "exit 0" and not failed
            else:
                as_expected = ended != "exit 0" and all(test in failed for test in expected)
            shown = f"failed: {', '.join(failed) or 'nothing'}"
        compiled = "could not compile" not in out
        as_expected = as_expected and compiled
        row = f"broken|{name}|{target}|{ended}|{shown}|as expected: {as_expected}"
        summary.append(row)
        if not as_expected:
            wrong.append(f"{name} ({target})")
            if not compiled:
                for line in [line for line in lines if line.startswith(("error", "  -->", "warning: unused"))][:30]:
                    print("   ", line[:300])
    print("===== summary")
    for row in summary:
        print(row)
    if wrong:
        print(f"NOT AS EXPECTED: {wrong}")
        return 1
    print("the tests pass on the code as it is, and each broken version fails where it is expected to")
    return 0


def fork(checkout: pathlib.Path) -> int:
    manifest = str(checkout / "Cargo.toml")
    wrong = []
    summary = []
    left_behind = ["ipc_channel-*"]

    print("===== the fork's tests, as they are", flush=True)
    ended, out = run(["cargo", "test", "--locked", "--manifest-path", manifest], 1500, left_behind)
    for line in out.splitlines():
        if line.startswith("test result") or "FAILED" in line or "child_channel" in line:
            print("   ", line[:300])
    passed = passed_tests(out, TESTS_OF_THE_TOPIC)
    as_expected = ended == "exit 0" and passed == TESTS_OF_THE_TOPIC
    summary.append(
        f"fork|as it is|{ended}|passed: {len(passed)} of the topic's {len(TESTS_OF_THE_TOPIC)}|as expected: {as_expected}"
    )
    if not as_expected:
        wrong.append("as it is")

    # The tests of the topic alone, with what they print: what a channel costs, and how soon an end is seen to be gone.
    command = ["cargo", "test", "--locked", "--manifest-path", manifest, "--lib", "--", "child_channel"]
    print("===== the tests of the topic, with what they print", flush=True)
    ended, out = run(command + ["--nocapture", "--test-threads=1"], 900, left_behind)
    for line in out.splitlines():
        if re.search(r"^test result|microseconds|after the kill|FAILED|^error", line):
            print("   ", line[:300])
    if ended != "exit 0":
        wrong.append("the tests of the topic alone")

    for name, edits, must_fail in BROKEN_FORK:
        originals = replace(checkout, edits)
        if originals is None:
            return 2
        print(f"===== {name}", flush=True)
        ended, out = run(command, 900, left_behind)
        restore(originals)
        for line in out.splitlines():
            if re.search(r"^test \S+ \.\.\. \w+$|^test result|^error", line):
                print("   ", line[:300])
        failed = failed_tests(out, TESTS_OF_THE_TOPIC)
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
    if len(sys.argv) == 3 and sys.argv[1] == "probe":
        return probe(pathlib.Path(sys.argv[2]).resolve())
    print("usage: no_named_pipes_broken.py fork <checkout of the fork> | probe <checkout of the fork>")
    return 2


if __name__ == "__main__":
    sys.exit(main())
