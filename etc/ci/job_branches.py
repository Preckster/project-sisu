#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Deletes the branches of jobs started by hand whose runs have ended (issue #1286, docs/checks.md, "Jobs by hand").

Usage: python3 etc/ci/job_branches.py [--dry-run] [--repo OWNER/NAME] | --self-test

A branch is deleted only if all of this holds: its name begins with `job/`; a run exists for the commit it
points to; every run on it, of any workflow, has ended; and each of them was cancelled or ended more than
24 hours ago. The results of a run are not in the branch and stay for their 7 days.

`--dry-run` prints every branch with what would happen to it and why, and changes nothing. Without it, only
the deleted branches and what went wrong are printed, so that a scheduled call is silent when there was
nothing to do. It asks and deletes with `gh`. Exit code 0: done; 1: something could not be asked or deleted.
"""

import argparse
import contextlib
import datetime
import io
import json
import subprocess
import sys
import urllib.parse

REPO = "preck-dev/project-sisu"
PREFIX = "job/"
AGE = datetime.timedelta(hours=24)


def gh(*args):
    """The lines `gh api` prints; raises RuntimeError when it fails."""
    done = subprocess.run(["gh", "api", *args], stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=300)
    if done.returncode != 0:
        raise RuntimeError(f"gh api failed: {done.stderr.strip()[-300:]}")
    return done.stdout.splitlines()


def branches(repo, api):
    """The `job/` branches and the commit each points to."""
    lines = api(
        "--paginate",
        f"repos/{repo}/git/matching-refs/heads/{PREFIX}",
        "--jq",
        ".[] | [.ref, .object.sha] | @tsv",
    )
    found = {}
    for line in lines:
        ref, sha = line.split("\t")
        found[ref.removeprefix("refs/heads/")] = sha
    return found


def runs_of(repo, branch, api):
    """Every run of every workflow on the branch."""
    lines = api(
        "--paginate",
        f"repos/{repo}/actions/runs?branch={urllib.parse.quote(branch, safe='')}&per_page=100",
        "--jq",
        ".workflow_runs[] | {status, conclusion, head_sha, updated_at}",
    )
    return [json.loads(line) for line in lines]


def choose(branch, head, runs, now):
    """(delete it?, why)."""
    if not branch.startswith(PREFIX):
        return False, "not a branch of a job"
    if any(run["status"] != "completed" for run in runs):
        return False, "a run waits or runs"
    # Without a run for its commit, the branch may just have been pushed and its run not be listed yet.
    if not any(run["head_sha"] == head for run in runs):
        return False, "no run of its commit"
    for run in runs:
        ended = datetime.datetime.fromisoformat(run["updated_at"])
        if run["conclusion"] != "cancelled" and now - ended <= AGE:
            return False, "a run ended less than 24 hours ago"
    if all(run["conclusion"] == "cancelled" for run in runs):
        return True, "cancelled"
    return True, "every run has ended"


def clean(repo, dry_run, api, now):
    failed = False
    deleted = kept = 0
    for branch, head in sorted(branches(repo, api).items()):
        try:
            delete, why = choose(branch, head, runs_of(repo, branch, api), now)
            if delete and not dry_run:
                # Others were deleted since the list was read: look at this one once more.
                current = branches(repo, api).get(branch)
                if current is None:
                    continue
                delete, why = choose(branch, current, runs_of(repo, branch, api), now)
                if delete:
                    api("-X", "DELETE", f"repos/{repo}/git/refs/heads/{urllib.parse.quote(branch)}")
        except (RuntimeError, ValueError, KeyError, subprocess.SubprocessError) as error:
            print(f"left {branch}: {error}")
            failed = True
            continue
        if delete:
            deleted += 1
            print(f"{'would delete' if dry_run else 'deleted'} {branch}: {why}")
        else:
            kept += 1
            if dry_run:
                print(f"would keep {branch}: {why}")
    if dry_run:
        print(f"would delete {deleted} branches, keep {kept}")
    elif deleted:
        print(f"deleted {deleted} branches of jobs, kept {kept}")
    return 1 if failed else 0


def self_test():
    now = datetime.datetime(2000, 1, 10, 12, tzinfo=datetime.timezone.utc)

    def run(hours, conclusion="success", status="completed", sha="head"):
        ended = (now - datetime.timedelta(hours=hours)).strftime("%Y-%m-%dT%H:%M:%SZ")
        return {"status": status, "conclusion": conclusion, "head_sha": sha, "updated_at": ended}

    cases = [
        ("job/a", [run(25)], True),
        ("job/a", [run(25, "failure")], True),
        ("job/a", [run(24)], False),
        ("job/a", [run(1)], False),
        ("job/a", [run(0, "cancelled")], True),
        ("job/a", [run(25), run(1)], False),
        ("job/a", [run(1), run(25)], False),
        ("job/a", [run(25), run(0, "cancelled")], True),
        ("job/a", [run(1), run(0, "cancelled")], False),
        ("job/a", [run(99), run(99, None, "queued")], False),
        ("job/a", [run(99), run(99, None, "in_progress")], False),
        ("job/a", [run(99, None, "waiting")], False),
        ("job/a", [run(99, "cancelled"), run(99, None, "pending")], False),
        ("job/a", [], False),
        ("job/a", [run(99, sha="older")], False),
        ("job/a", [run(99, sha="older"), run(25)], True),
        ("dev", [run(99)], False),
        ("scratch/job/a", [run(99)], False),
        ("jobs/a", [run(99)], False),
    ]
    for number, (branch, runs, expected) in enumerate(cases):
        assert choose(branch, "head", runs, now)[0] is expected, f"case {number}"

    # The whole pass, against a GitHub in memory.
    refs = {"job/old": "head", "job/busy": "head", "job/new": "head", "job/again": "head", "job/x#1": "head"}
    runs_of = {
        "job/old": [run(30)],
        "job/busy": [run(30), run(0, None, "in_progress")],
        "job/new": [run(1)],
        "job/again": [run(30)],
        "job/x#1": [run(30)],
    }
    calls, asked, once = [], [], ["job/again"]

    def api(*args):
        calls.append(args)
        if args[:2] == ("-X", "DELETE"):
            name = urllib.parse.unquote(args[2].split("/git/refs/heads/")[1])
            del refs[name]
            return []
        path = args[1]
        if "/matching-refs/" in path:
            assert path.endswith("/heads/job/")
            return [f"refs/heads/{name}\t{sha}" for name, sha in refs.items()]
        name = urllib.parse.unquote(path.split("?branch=")[1].split("&")[0])
        # A run of job/again is started between the first look and the second.
        if name in once and name in asked:
            once.remove(name)
            return [json.dumps(r) for r in runs_of[name] + [run(0, None, "queued")]]
        asked.append(name)
        if name == "job/broken":
            raise RuntimeError("no answer")
        return [json.dumps(r) for r in runs_of[name]]

    def output(dry_run):
        asked.clear()
        text = io.StringIO()
        with contextlib.redirect_stdout(text):
            code = clean("o/r", dry_run, api, now)
        return code, text.getvalue()

    code, text = output(True)
    assert code == 0 and len(refs) == 5 and not any(c[0] == "-X" for c in calls), text
    assert "would delete job/old" in text and "would keep job/busy" in text and "would delete 3 branches" in text, text
    code, text = output(False)
    assert code == 0 and sorted(refs) == ["job/again", "job/busy", "job/new"], refs
    assert "deleted job/old" in text and "job/busy" not in text and "deleted 2 branches of jobs, kept 3" in text, text
    deletes = [c[2] for c in calls if c[0] == "-X"]
    assert "repos/o/r/git/refs/heads/job/x%231" in deletes, deletes
    code, text = output(False)
    assert code == 0 and "deleted job/again" in text, text
    code, text = output(False)
    assert code == 0 and text == "", text
    refs["job/broken"] = "head"
    code, text = output(False)
    assert code == 1 and "left job/broken: no answer" in text, text
    print("job_branches.py: the self-test passed")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--repo", default=REPO)
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return 0
    try:
        return clean(args.repo, args.dry_run, gh, datetime.datetime.now(datetime.timezone.utc))
    except (RuntimeError, ValueError, OSError, subprocess.SubprocessError) as error:
        print(f"job_branches.py: {error}")
        return 1


if __name__ == "__main__":
    sys.exit(main())
