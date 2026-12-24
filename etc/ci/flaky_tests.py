#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Name the tests that passed only on a second or later try (issue #879).

`NEXTEST_RETRIES` keeps such a run green, so nobody would see it. This reads the JUnit file of the
nextest profile `ci`, writes a warning for each such test (GitHub shows it on the run and its checks)
and lists them in the summary of the job. It never fails the job.

  flaky_tests.py JUNIT_FILE
  flaky_tests.py --self-test
"""

import os
import sys
import tempfile
import xml.etree.ElementTree as ElementTree

# What nextest puts into a test case for each try that did not pass, when a later one did.
FLAKY = ("flakyFailure", "flakyError")


def flaky_tests(path):
    """(test, number of tries that did not pass) of each test that passed only after a retry."""
    found = []
    for case in ElementTree.parse(path).getroot().iter("testcase"):
        tries = sum(1 for child in case if child.tag in FLAKY)
        if tries:
            found.append((f"{case.get('classname')} {case.get('name')}", tries))
    return found


def report(path):
    """(lines for the log, text for the summary)."""
    if not os.path.isfile(path):
        return [f"::warning::No list of tests that passed only on a retry: there is no {path}."], ""
    try:
        found = flaky_tests(path)
    except ElementTree.ParseError as error:
        return [f"::warning::No list of tests that passed only on a retry: {path} cannot be read ({error})."], ""
    if not found:
        return ["No test passed only on a retry."], ""
    lines = [
        f"::warning title=Passed only on a retry::{test} did not pass {tries} time(s) before it passed."
        for test, tries in found
    ]
    summary = "### Tests that passed only on a retry\n\n"
    summary += "".join(f"- `{test}`: {tries} failed try or tries before the pass\n" for test, tries in found)
    return lines, summary


def self_test():
    junit = """<testsuites><testsuite name="a">
      <testcase classname="servo::one" name="passes"/>
      <testcase classname="servo::two" name="second_time"><flakyFailure/></testcase>
      <testcase classname="servo::three" name="third_time"><flakyError/><flakyFailure/><system-out/></testcase>
      <testcase classname="servo::four" name="always_fails"><failure/><rerunFailure/></testcase>
    </testsuite></testsuites>"""
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "junit.xml")
        with open(path, "w", encoding="utf-8") as file:
            file.write(junit)
        assert flaky_tests(path) == [("servo::two second_time", 1), ("servo::three third_time", 2)]
        lines, summary = report(path)
        assert len(lines) == 2 and all(line.startswith("::warning ") for line in lines), lines
        assert "servo::two second_time" in summary and "servo::four" not in summary, summary
        with open(path, "w", encoding="utf-8") as file:
            file.write('<testsuites><testsuite><testcase classname="a" name="b"/></testsuite></testsuites>')
        assert report(path) == (["No test passed only on a retry."], "")
        lines, summary = report(os.path.join(folder, "absent.xml"))
        assert lines[0].startswith("::warning::") and summary == ""
        for broken in ("", junit[: len(junit) // 2]):
            with open(path, "w", encoding="utf-8") as file:
                file.write(broken)
            lines, summary = report(path)
            assert lines[0].startswith("::warning::") and summary == "", lines
    print("self-test passed")


def main(arguments):
    if arguments == ["--self-test"]:
        self_test()
        return 0
    if len(arguments) != 1:
        print(__doc__, file=sys.stderr)
        return 2
    lines, summary = report(arguments[0])
    print("\n".join(lines))
    target = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary and target:
        with open(target, "a", encoding="utf-8") as file:
            file.write(summary)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
