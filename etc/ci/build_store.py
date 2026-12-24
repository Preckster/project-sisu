# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""A part's own store of compiled crates, kept as an artifact (issue #592, docs/checks.md, "The build cache").

Usage: python3 etc/ci/build_store.py fetch <system>-<part>, one of STORES
       python3 etc/ci/build_store.py prune linux|windows
       python3 etc/ci/build_store.py handed-on windows
       python3 etc/ci/build_store.py --self-test

A push to `dev` uploads the folder of sccache as `store.tar` in the artifact `sccache-store-<store>`. `fetch`
unpacks the newest one into SCCACHE_DIR and writes `found=true` to GITHUB_OUTPUT. It never fails the job: without a
store the part builds without it. A download that fails is tried once more. A pull request can upload an artifact of
any name from its own run, so the
artifact is never looked up by its name alone: only the runs that `trusted` accepts are asked for it.

`prune` deletes every store of a system that is older than the newest trusted one. It needs `actions: write`.

`handed-on windows` deletes, when PUBLISHED is `true`, the folder that the jobs of this run handed to the job that
made the download from it. It needs `actions: write` too.

All need `gh`, `GH_TOKEN` and the `GITHUB_*` variables of the run.
"""

import json
import os
import shutil
import subprocess
import sys

DEV = "dev"
# One store for each part of the two build workflows (etc/ci/builds_needed.py, `PARTS`).
STORES = {
    **{f"linux-{part}": "build-linux.yml" for part in ("boa", "build", "unit", "engines", "pages")},
    **{f"windows-{part}": "build-windows.yml" for part in ("boa", "build", "window", "unit")},
}
# Seconds that one call of `gh` may take. It does not give up a stalled download by itself.
GH_TIMEOUT = 300


def artifact_name(store: str) -> str:
    return f"sccache-store-{store}"


def gh(arguments: list[str]) -> tuple[int, str, str]:
    try:
        # GitHub answers in UTF-8, with the titles of commits in it. Python on Windows would read cp1252.
        done = subprocess.run(
            ["gh", *arguments], capture_output=True, encoding="utf-8", errors="replace", timeout=GH_TIMEOUT
        )
    except subprocess.TimeoutExpired:
        return 124, "", f"gh did not finish within {GH_TIMEOUT} s"
    return done.returncode, done.stdout, done.stderr


def ask(api, url: str) -> dict:
    code, out, error = api(["api", url])
    if code != 0:
        raise OSError(error.strip())
    return json.loads(out)


def trusted(run: dict, repository: str, workflow: str) -> bool:
    """Whether a run's artifacts may be unpacked: a run of the build workflow itself, for a push to `dev` of this
    repository. A pull request's run has another event, whatever its branch is called."""
    return (
        run.get("event") == "push"
        and run.get("head_branch") == DEV
        and (run.get("head_repository") or {}).get("full_name") == repository
        and run.get("path") == f".github/workflows/{workflow}"
    )


def newest(store: str, repository: str, api) -> tuple[int, dict] | None:
    """The run and the artifact of the newest trusted store. A run that is not finished, or in which another part
    failed, counts too: an artifact is there only when its upload is complete."""
    workflow = STORES[store]
    name = artifact_name(store)
    # One call when there is no store at all, not one for each run. What it lists is not used: a pull request's
    # artifact is in that list too.
    if not ask(api, f"repos/{repository}/actions/artifacts?name={name}&per_page=1")["artifacts"]:
        return None
    url = f"repos/{repository}/actions/workflows/{workflow}/runs?branch={DEV}&event=push&per_page=100"
    for run in ask(api, url)["workflow_runs"]:
        # A push that waits is cancelled by the next one. Such a run has no store and is not worth a call.
        if run.get("conclusion") == "cancelled" or not trusted(run, repository, workflow):
            continue
        for artifact in ask(api, f"repos/{repository}/actions/runs/{run['id']}/artifacts?name={name}")["artifacts"]:
            if artifact["name"] == name and not artifact["expired"]:
                return run["id"], artifact
    return None


def fetch(store: str, environment: dict[str, str], api=gh) -> bool:
    repository = environment["GITHUB_REPOSITORY"]
    folder = environment["SCCACHE_DIR"]
    download = os.path.join(environment["RUNNER_TEMP"], "store-download")
    try:
        found = newest(store, repository, api)
        if not found:
            print("There is no store yet.")
            return False
        run, artifact = found
        print(f"The store of run {run}: {artifact['size_in_bytes']} bytes")
        command = ["run", "download", str(run), "--repo", repository, "--name", artifact_name(store), "--dir", download]
        code, _, error = api(command)
        if code != 0:
            print(f"::warning::The download failed and is tried once more: {error.strip()}")
            shutil.rmtree(download, ignore_errors=True)
            code, _, error = api(command)
        if code != 0:
            raise OSError(error.strip())
        os.makedirs(folder, exist_ok=True)
        # A relative name: GNU tar, which a Windows runner has, takes `D:` in an archive's name for a host.
        subprocess.run(["tar", "-xf", "store.tar", "-C", os.path.abspath(folder)], cwd=download, check=True)
        return True
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        print(f"::warning::The store could not be had, so the part builds without it: {error}")
        # Half a store is not used.
        shutil.rmtree(folder, ignore_errors=True)
        os.makedirs(folder, exist_ok=True)
        return False
    finally:
        shutil.rmtree(download, ignore_errors=True)


def delete(label: str, artifact: dict, repository: str, api) -> int:
    """Delete one artifact. One that is gone already is no failure."""
    code, _, error = api(["api", "--method", "DELETE", f"repos/{repository}/actions/artifacts/{artifact['id']}"])
    if code == 0:
        print(f"{label}: deleted {artifact['id']} ({artifact['size_in_bytes']} bytes)")
    elif "HTTP 404" not in error:
        print(f"{label}: not deleted: {artifact['id']}: {error.strip()}")
        return 1
    return 0


def handed_on(environment: dict[str, str], api=gh) -> int:
    if environment.get("GITHUB_EVENT_NAME") != "push" or environment.get("GITHUB_REF") != f"refs/heads/{DEV}":
        print("Not a push to dev: nothing is deleted.")
        return 1
    repository = environment["GITHUB_REPOSITORY"]
    url = f"repos/{repository}/actions/runs/{environment['GITHUB_RUN_ID']}/artifacts?per_page=100"
    try:
        artifacts = ask(api, url)["artifacts"]
    except (OSError, ValueError, KeyError) as error:
        print(f"The artifacts of this run could not be listed, so nothing is deleted: {error}")
        return 1
    failed = 0
    for artifact in artifacts:
        name = artifact["name"]
        if name == "windows-programs-staged" and environment.get("PUBLISHED") == "true":
            failed |= delete(name, artifact, repository, api)
    return failed


def prune(system: str, environment: dict[str, str], api=gh) -> int:
    if environment.get("GITHUB_EVENT_NAME") != "push" or environment.get("GITHUB_REF") != f"refs/heads/{DEV}":
        print("Not a push to dev: nothing is deleted.")
        return 1
    repository = environment["GITHUB_REPOSITORY"]
    failed = 0
    for store in (s for s in STORES if s.startswith(f"{system}-")):
        try:
            found = newest(store, repository, api)
            if not found:
                print(f"{store}: there is no store, so nothing is deleted.")
                continue
            kept = found[1]
            url = f"repos/{repository}/actions/artifacts?name={artifact_name(store)}&per_page=100"
            # Ids grow with time: a store that a later push has uploaded since stays.
            older = [a for a in ask(api, url)["artifacts"] if a["id"] < kept["id"] and not a["expired"]]
        except (OSError, ValueError, KeyError) as error:
            print(f"{store}: the stores could not be listed, so nothing is deleted: {error}")
            failed = 1
            continue
        print(f"{store}: kept {kept['id']} ({kept['size_in_bytes']} bytes)")
        for artifact in older:
            failed |= delete(store, artifact, repository, api)
    return failed


def self_test() -> int:
    """Run `fetch` and `prune` against made-up runs. Nothing is asked of GitHub."""
    import tempfile
    import time

    repository = "o/r"

    def run(number: int, **changes) -> dict:
        made = {
            "id": number,
            "event": "push",
            "head_branch": DEV,
            "head_repository": {"full_name": repository},
            "path": ".github/workflows/build-linux.yml",
        }
        return {**made, **changes}

    def artifact(number: int, expired: bool = False, store: str = "linux-boa") -> dict:
        return {"id": number, "name": artifact_name(store), "size_in_bytes": 1, "expired": expired}

    def api_of(runs, artifacts, calls, download_code=0, list_code=0, cut_off=False, delete_error="", failures=0):
        def api(arguments):
            calls.append(arguments)
            if arguments[0] == "run":
                # The first `failures` downloads break off and leave a folder behind.
                if sum(c[0] == "run" for c in calls) <= failures:
                    os.makedirs(arguments[arguments.index("--dir") + 1])
                    return 1, "", "HTTP 500"
                folder = os.path.abspath(arguments[arguments.index("--dir") + 1])
                os.makedirs(folder)
                source = os.path.join(os.path.dirname(folder), "entry")
                with open(source, "w") as file:
                    file.write("x")
                subprocess.run(
                    ["tar", "-cf", os.path.join(folder, "store.tar"), "-C", os.path.dirname(folder), "entry"],
                    check=True,
                )
                os.remove(source)
                if cut_off:
                    # A second, larger file of which only the start arrives: tar unpacks the first, then fails.
                    with open(source, "wb") as file:
                        file.write(b"y" * 100_000)
                    with open(os.path.join(os.path.dirname(folder), "first"), "w") as file:
                        file.write("x")
                    tar = os.path.join(folder, "store.tar")
                    subprocess.run(["tar", "-cf", tar, "-C", os.path.dirname(folder), "first", "entry"], check=True)
                    os.truncate(tar, 4096)
                return download_code, "", "HTTP 500"
            url = arguments[-1]
            if list_code:
                return list_code, "", "HTTP 500"
            if "--method" in arguments:
                return int(bool(delete_error)), "", delete_error
            if "/workflows/" in url:
                per_page = int(url.rsplit("per_page=", 1)[1])
                return 0, json.dumps({"workflow_runs": runs[:per_page]}), ""
            if "/runs/" in url:
                number = int(url.split("/runs/")[1].split("/")[0])
                return 0, json.dumps({"artifacts": artifacts.get(number, [])}), ""
            named = url.split("name=")[1].split("&")[0]
            every = [a for found in artifacts.values() for a in found]
            return 0, json.dumps({"artifacts": [a for a in every if a["name"] == named]}), ""

        return api

    failed = 0

    def expect(what: str, got, wanted) -> None:
        nonlocal failed
        if got == wanted:
            print(f"self-test: {what}: as expected")
        else:
            print(f"self-test: {what}: got {got!r}, wanted {wanted!r}")
            failed = 1

    def fetched(runs, artifacts, **codes):
        with tempfile.TemporaryDirectory() as temporary:
            folder = os.path.join(temporary, "sccache")
            environment = {"GITHUB_REPOSITORY": repository, "SCCACHE_DIR": folder, "RUNNER_TEMP": temporary}
            calls = []
            found = fetch("linux-boa", environment, api_of(runs, artifacts, calls, **codes))
            files = sorted(os.listdir(folder)) if os.path.isdir(folder) else []
            return found, files, [c[2] for c in calls if c[0] == "run"]

    one = {1: [artifact(10)]}
    expect("a push to dev", fetched([run(1)], one), (True, ["entry"], ["1"]))
    for what, other in {
        "a pull request": {"event": "pull_request"},
        "another branch": {"head_branch": "scratch/x"},
        "another repository": {"head_repository": {"full_name": "someone/r"}},
        "no repository": {"head_repository": None},
        "another workflow": {"path": ".github/workflows/trial.yml"},
    }.items():
        expect(what, fetched([run(1, **other)], one), (False, [], []))
    both = {1: [artifact(10)], 2: [artifact(20)]}
    expect(
        "a newer pull request's store", fetched([run(2, event="pull_request"), run(1)], both), (True, ["entry"], ["1"])
    )
    expect("a run with no store yet", fetched([run(2), run(1)], one), (True, ["entry"], ["1"]))
    expect("an expired store", fetched([run(1)], {1: [artifact(10, True)]}), (False, [], []))
    expect("the list fails", fetched([run(1)], one, list_code=1), (False, [], []))
    expect("the download fails twice", fetched([run(1)], one, download_code=1), (False, [], ["1", "1"]))
    expect("the second download works", fetched([run(1)], one, failures=1), (True, ["entry"], ["1", "1"]))
    calls = []
    found = newest("linux-unit", repository, api_of([run(number) for number in range(9, 0, -1)], one, calls))
    expect("no artifact of that name: one call", (found, len(calls)), (None, 1))

    expect("a cut-off store", fetched([run(1)], one, cut_off=True), (False, [], ["1"]))

    # A Windows runner's temporary folder begins with `D:`, which GNU tar reads as a host.
    with tempfile.TemporaryDirectory() as temporary:
        before = os.getcwd()
        os.chdir(temporary)
        try:
            os.mkdir("D:t")
            environment = {"GITHUB_REPOSITORY": repository, "SCCACHE_DIR": "D:t/sccache", "RUNNER_TEMP": "D:t"}
            expect("a folder with a drive letter", fetch("linux-boa", environment, api_of([run(1)], one, [])), True)
        finally:
            os.chdir(before)

    windows = {1: [artifact(10, store="windows-boa")]}
    of_windows = run(1, path=".github/workflows/build-windows.yml")
    with tempfile.TemporaryDirectory() as temporary:
        environment = {"GITHUB_REPOSITORY": repository, "SCCACHE_DIR": f"{temporary}/s", "RUNNER_TEMP": temporary}
        found = fetch("windows-boa", environment, api_of([of_windows], windows, []))
        expect("the Windows store", found, True)

    calls = []
    found = newest("linux-boa", repository, api_of([run(2, conclusion="cancelled"), run(1)], both, calls))
    asked = [c[-1].split("/runs/")[1].split("/")[0] for c in calls if "/runs/" in c[-1]]
    expect("a newer cancelled run is not asked", (found and found[0], asked), (1, ["1"]))
    many = [run(number) for number in range(100, 1, -1)] + [run(1)]
    expect("a store 100 runs back", fetched(many, one), (True, ["entry"], ["1"]))

    # The real `gh()`, with a `gh` that answers both lists and then stalls in the download.
    global GH_TIMEOUT
    with tempfile.TemporaryDirectory() as temporary:
        answers = json.dumps({"workflow_runs": [run(1)], "artifacts": one[1]})
        with open(os.path.join(temporary, "gh"), "w") as file:
            file.write(f"#!/bin/sh\n[ \"$1\" = api ] || exec sleep 5\necho '{answers}'\n")
        os.chmod(os.path.join(temporary, "gh"), 0o755)
        environment = {
            "GITHUB_REPOSITORY": repository,
            "SCCACHE_DIR": os.path.join(temporary, "sccache"),
            "RUNNER_TEMP": temporary,
        }
        path, limit = os.environ["PATH"], GH_TIMEOUT
        os.environ["PATH"], GH_TIMEOUT = f"{temporary}{os.pathsep}{path}", 1
        try:
            started = time.monotonic()
            found = fetch("linux-boa", environment)
            expect("a download that stalls", (found, time.monotonic() - started < 4), (False, True))
        finally:
            os.environ["PATH"], GH_TIMEOUT = path, limit

    # The real `gh()` on a system whose own encoding is not UTF-8, as on a Windows runner.
    with tempfile.TemporaryDirectory() as temporary:
        with open(os.path.join(temporary, "gh"), "w") as file:
            # The two bytes of U+00CF in UTF-8. cp1252 has no character for the second.
            file.write('#!/bin/sh\nprintf \'{"title": "\\303\\217"}\'\n')
        os.chmod(os.path.join(temporary, "gh"), 0o755)
        path, encoding = os.environ["PATH"], subprocess._text_encoding
        os.environ["PATH"], subprocess._text_encoding = f"{temporary}{os.pathsep}{path}", lambda: "cp1252"
        try:
            try:
                answer = ask(gh, "any")
            except (UnicodeDecodeError, TypeError) as error:
                answer = type(error).__name__
            expect("an answer in UTF-8 on Windows", answer, {"title": "\u00cf"})
        finally:
            os.environ["PATH"], subprocess._text_encoding = path, encoding

    def pruned(runs, artifacts, event="push", ref="refs/heads/dev", system="linux", delete_error=""):
        environment = {"GITHUB_EVENT_NAME": event, "GITHUB_REF": ref, "GITHUB_REPOSITORY": repository}
        calls = []
        code = prune(system, environment, api_of(runs, artifacts, calls, delete_error=delete_error))
        return code, [int(c[-1].rsplit("/", 1)[1]) for c in calls if "--method" in c]

    three = {1: [artifact(10)], 2: [artifact(20)], 3: [artifact(30)]}
    expect("the older stores go", pruned([run(2), run(1)], three), (0, [10]))
    refused = pruned([run(2), run(1)], three, delete_error="HTTP 403")
    expect("a delete that is refused", refused, (1, [10]))
    gone = pruned([run(2), run(1)], three, delete_error="HTTP 404")
    expect("a store that is gone already", gone, (0, [10]))
    of_build = {
        1: [artifact(10), artifact(11, store="linux-build")],
        2: [artifact(20), artifact(21, store="linux-build")],
    }
    expect("the older stores of both Linux parts go", pruned([run(2), run(1)], of_build), (0, [10, 11]))
    with tempfile.TemporaryDirectory() as temporary:
        environment = {"GITHUB_REPOSITORY": repository, "SCCACHE_DIR": f"{temporary}/s", "RUNNER_TEMP": temporary}
        calls = []
        found = fetch("linux-build", environment, api_of([run(2)], of_build, calls))
        asked = [c[c.index("--name") + 1] for c in calls if c[0] == "run"]
        expect("the build part's store", (found, asked), (True, ["sccache-store-linux-build"]))
    both_systems = {1: [artifact(10), artifact(11, store="windows-boa")], 2: [artifact(21, store="windows-boa")]}
    of_windows = [run(number, path=".github/workflows/build-windows.yml") for number in (2, 1)]
    expect("the older Windows stores go", pruned(of_windows, both_systems, system="windows"), (0, [11]))
    calls = []
    environment = {"GITHUB_EVENT_NAME": "push", "GITHUB_REF": "refs/heads/dev", "GITHUB_REPOSITORY": repository}
    prune("windows", environment, api_of(of_windows, both_systems, calls))
    asked = {c[-1].split("/workflows/")[1].split("/")[0] for c in calls if "/workflows/" in c[-1]}
    expect("a system's stores only", asked, {"build-windows.yml"})
    expect("no trusted store", pruned([run(2, event="pull_request")], three), (0, []))
    expect("prune for a pull request", pruned([run(2)], three, "pull_request"), (1, []))
    expect("prune for a push to main", pruned([run(2)], three, ref="refs/heads/main"), (1, []))

    def cleared(published="true", event="push", ref="refs/heads/dev", list_code=0, delete_error=""):
        names = ["windows-programs-staged", "sccache-store-windows-boa", "windows-test-build-0"]
        of_run = {7: [{"id": n, "name": name, "size_in_bytes": 1} for n, name in enumerate(names)], 8: [artifact(80)]}
        environment = {
            "GITHUB_EVENT_NAME": event,
            "GITHUB_REF": ref,
            "GITHUB_REPOSITORY": repository,
            "GITHUB_RUN_ID": "7",
            "PUBLISHED": published,
        }
        calls = []
        api = api_of([], of_run, calls, list_code=list_code, delete_error=delete_error)
        code = handed_on(environment, api)
        return code, [names[int(c[-1].rsplit("/", 1)[1])] for c in calls if "--method" in c]

    expect("handed on", cleared(), (0, ["windows-programs-staged"]))
    expect("no download was made", cleared("false"), (0, []))
    expect("handed on for a pull request", cleared(event="pull_request"), (1, []))
    expect("handed on for a push to main", cleared(ref="refs/heads/main"), (1, []))
    expect("the run's list fails", cleared(list_code=1), (1, []))
    refused = cleared(delete_error="HTTP 403")
    expect("handed on, a delete that is refused", refused, (1, ["windows-programs-staged"]))
    return failed


def main() -> int:
    arguments = sys.argv[1:]
    if arguments == ["--self-test"]:
        return self_test()
    if len(arguments) == 2 and arguments[0] == "fetch" and arguments[1] in STORES:
        found = fetch(arguments[1], dict(os.environ))
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
            output.write(f"found={'true' if found else 'false'}\n")
        return 0
    if len(arguments) == 2 and arguments[0] == "prune" and arguments[1] in ("linux", "windows"):
        return prune(arguments[1], dict(os.environ))
    if arguments == ["handed-on", "windows"]:
        return handed_on(dict(os.environ))
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main())
