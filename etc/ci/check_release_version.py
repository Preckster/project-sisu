#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""A release's tag must name the version of the program (issue #963, docs/checks.md, "Releases").

Usage: python3 etc/ci/check_release_version.py <tag> <Cargo.toml of preck-shell>
       python3 etc/ci/check_release_version.py --self-test

The release workflow runs it before it builds anything. 0.3.0 was published while the program
said 0.2.0.
"""

import os
import sys
import tempfile
import tomllib


def problem(tag: str, manifest: str) -> str | None:
    """What is wrong with the pair, or None if the tag is `v` and the version of the package."""
    version = tomllib.loads(manifest).get("package", {}).get("version")
    if not isinstance(version, str):
        return "the manifest has no version of its own in [package]"
    if tag != f"v{version}":
        return (
            f"the tag {tag} and the version of the program, {version}, differ. "
            f"The tag of this code would be v{version}. Nothing is attached; see CONTRIBUTING.md, "
            '"Branches and releases"'
        )
    return None


def self_test() -> None:
    manifest = '[package]\nname = "x"\nversion = "1.4.2"\n\n[dependencies.y]\nversion = "9.0.0"\n'
    assert problem("v1.4.2", manifest) is None
    for tag in ["v1.4.3", "v9.0.0", "1.4.2", "v1.4.2-rc.1", "v1.4"]:
        assert "differ" in (problem(tag, manifest) or ""), tag
    assert problem("v1.4.2-rc.1", manifest.replace("1.4.2", "1.4.2-rc.1")) is None
    for other in ["[package]\nversion.workspace = true\n", "[workspace]\n"]:
        assert "no version" in (problem("v1.4.2", other) or ""), other
    # The workflow reads the exit code.
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "Cargo.toml")
        with open(path, "w", encoding="utf-8") as file:
            file.write(manifest)
        assert main(["v1.4.2", path]) == 0
        assert main(["v1.4.3", path]) == 1
    print("check_release_version: self-test passed")


def main(arguments: list[str]) -> int:
    if arguments == ["--self-test"]:
        self_test()
        return 0
    if len(arguments) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    tag, path = arguments
    with open(path, encoding="utf-8") as file:
        wrong = problem(tag, file.read())
    if wrong:
        print(f"error: {wrong}.", file=sys.stderr)
        return 1
    print(f"The tag {tag} names the version of the program.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
