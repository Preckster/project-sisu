# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Keeps only the newest build cache of one kind on `dev` (issue #571, docs/checks.md, "The build cache").

Usage: python3 etc/ci/prune_build_caches.py linux|windows
       python3 etc/ci/prune_build_caches.py --self-test

One push to `dev` saves about 8.4 GB of caches and GitHub keeps 10 GB for the repository, so the older ones have
to go, or GitHub removes some by itself, maybe the only Linux one. The jobs `linux-cache-prune` and
`windows-cache-prune` run this after the job that saves the cache. It needs `gh`, `GH_TOKEN` with `actions: write`,
and the `GITHUB_*` variables of the run.

It deletes nothing unless the run is a push to `dev` and the cache of this run's commit is in the list:
`actions/cache/save` only warns when a save fails, and the previous cache must then stay.
"""

import json
import os
import subprocess
import sys

DEV = "refs/heads/dev"
KINDS = ("linux", "windows")


def gh(arguments: list[str]) -> tuple[int, str, str]:
    done = subprocess.run(["gh", "api", *arguments], capture_output=True, text=True)
    return done.returncode, done.stdout, done.stderr


def prune(kind: str, environment: dict[str, str], api=gh) -> int:
    if environment.get("GITHUB_EVENT_NAME") != "push" or environment.get("GITHUB_REF") != DEV:
        print("Not a push to dev: nothing is deleted.")
        return 1
    caches_url = f"repos/{environment['GITHUB_REPOSITORY']}/actions/caches"
    prefix = f"sccache-{kind}-"
    code, out, error = api(
        ["--paginate", f"{caches_url}?ref={DEV}&key={prefix}&per_page=100", "--jq", ".actions_caches[] | @json"]
    )
    if code != 0:
        print(f"The caches could not be listed, so nothing is deleted: {error.strip()}")
        return 1
    caches = [json.loads(line) for line in out.splitlines() if line.strip()]
    caches = [c for c in caches if c["ref"] == DEV and c["key"].startswith(prefix)]
    if not any(c["key"].endswith(f"-{environment['GITHUB_SHA']}") for c in caches):
        print("::warning::This commit's build cache is not among the caches of dev (was the save lost?): ")
        print("nothing is deleted.")
        return 0
    # The times are all of one form (ISO 8601, UTC), so they sort as text. The newest is not always this run's:
    # a later push may have saved already.
    caches.sort(key=lambda c: (c["created_at"], c["id"]), reverse=True)
    print(f"Kept: {caches[0]['key']} ({caches[0]['size_in_bytes']} bytes)")
    failed = 0
    for cache in caches[1:]:
        code, _, error = api(["--method", "DELETE", f"{caches_url}/{cache['id']}"])
        if code == 0:
            print(f"Deleted: {cache['key']} ({cache['size_in_bytes']} bytes)")
        elif "HTTP 404" in error:
            print(f"Already gone: {cache['key']}")
        else:
            print(f"Not deleted: {cache['key']}: {error.strip()}")
            failed = 1
    return failed


def self_test() -> int:
    """Run `prune` against made-up lists of caches. Nothing is asked of GitHub."""

    def cache(number: int, key: str, ref: str = DEV) -> dict:
        return {
            "id": number,
            "key": key,
            "ref": ref,
            "size_in_bytes": 1,
            "created_at": f"2026-12-01T00:00:{number:02}.5Z",
        }

    push = {"GITHUB_EVENT_NAME": "push", "GITHUB_REF": DEV, "GITHUB_REPOSITORY": "o/r", "GITHUB_SHA": "bbb"}
    old = cache(1, "sccache-linux-hash-aaa")
    own = cache(2, "sccache-linux-hash-bbb")
    later = cache(3, "sccache-linux-other-ccc")
    others = [cache(4, "sccache-windows-hash-bbb"), cache(5, "sccache-linux-hash-ddd", "refs/pull/1/merge")]

    def run(caches, environment=push, list_code=0, delete=(0, "")):
        deleted = []

        def api(arguments):
            if arguments[0] == "--paginate":
                return list_code, "".join(json.dumps(c) + "\n" for c in caches), "HTTP 500"
            deleted.append(int(arguments[-1].rsplit("/", 1)[1]))
            return delete[0], "", delete[1]

        return prune("linux", environment, api), deleted

    cases = {
        "the older cache goes, whatever the order of the list": (run([old, own, *others]), (0, [1])),
        "a newer push has saved: its cache stays": (run([later, old, own]), (0, [2, 1])),
        "the save of this run is not there": (run([old, later, *others]), (0, [])),
        "this commit's cache is on a pull request only": (
            run([old, cache(6, "sccache-linux-hash-bbb", "refs/pull/1/merge")]),
            (0, []),
        ),
        "a pull request": (run([old, own], {**push, "GITHUB_EVENT_NAME": "pull_request"}), (1, [])),
        "a push to main": (run([old, own], {**push, "GITHUB_REF": "refs/heads/main"}), (1, [])),
        "the list fails": (run([old, own], list_code=1), (1, [])),
        "another run deleted it first": (run([old, own], delete=(1, "gh: Not Found (HTTP 404)")), (0, [1])),
        "a delete is refused": (run([old, own], delete=(1, "gh: Forbidden (HTTP 403)")), (1, [1])),
    }
    failed = 0
    for what, (got, expected) in cases.items():
        if got == expected:
            print(f"self-test: {what}: as expected")
        else:
            print(f"self-test: {what}: got {got}, expected {expected}")
            failed = 1
    return failed


def main() -> int:
    arguments = sys.argv[1:]
    if arguments == ["--self-test"]:
        return self_test()
    if len(arguments) != 1 or arguments[0] not in KINDS:
        print(__doc__)
        return 2
    return prune(arguments[0], dict(os.environ))


if __name__ == "__main__":
    sys.exit(main())
