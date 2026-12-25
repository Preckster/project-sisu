# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Checks the rules of the build cache in the workflows (issues #403 and #592, docs/checks.md, "The build cache").

Usage: python3 etc/ci/check_build_cache.py [--self-test] [root of the checkout]

The Linux and Windows build jobs keep compiled crates between runs: each part has a store of its own, an artifact.
Six rules hold it, and this script reads the workflows as text (no YAML library, no Rust, no build) and fails, naming
the file and the step, when one is broken:

1. Every `uses:` of every workflow names a full commit (40 hexadecimal digits), so that no action can change under
   us. (A tag such as `@v4` or a branch can be moved; a commit cannot.)
2. No workflow uses GitHub's cache action (`actions/cache`): its 10 GB do not hold what the parts compile.
3. Only `build-linux.yml`, `build-windows.yml` and `job.yml` switch sccache on: `release-build.yml`, which builds what
   is published, and every other workflow has no `sccache`, `SCCACHE`, `RUSTC_WRAPPER` or `CCACHE` anywhere in it.
4. No workflow gives a secret to a step (`secrets.` anywhere), and a step that checks out the code has
   `persist-credentials: false`. The sccache that the three workflows download is checked against a SHA-256 sum
   (`SCCACHE_SHA256`, 64 hexadecimal digits) before it is unpacked.
5. `actions: write` (which deletes artifacts) and `write-all` are given only to a job `...-store-prune` of the two
   build workflows, whose `if:` is a plain `&&` that holds `github.event_name == 'push'` and
   `github.ref == 'refs/heads/dev'`.
6. The stores. Each part of each build workflow (etc/ci/builds_needed.py, `PARTS`) has one in `etc/ci/build_store.py`,
   and the workflow fetches it, with no `if:`, and uploads it under that name; the steps that pack and upload it
   do not name the part (`github.job`, `matrix.`) in their `if:`. A store is uploaded (an artifact
   `sccache-store-...`) only by a step whose `if:` holds the two tests of rule 5 and nothing else that could let
   a pull request through, never by `job.yml`. No workflow takes an artifact of another run itself;
   `etc/ci/build_store.py` does, and it chooses only a run of the build workflow for a push to `dev` of this
   repository (this script runs that choice on made-up runs).

`--self-test` changes the workflows and that script in memory in thirty-five ways and fails unless the check fails
each time.
"""

import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_ROOT = os.path.dirname(os.path.dirname(HERE))
WORKFLOWS = os.path.join(".github", "workflows")
STORE_SCRIPT = "etc/ci/build_store.py"
PARTS_SCRIPT = "etc/ci/builds_needed.py"
CACHED = ("build-linux.yml", "build-windows.yml")
# Fetch a store and never upload one.
READERS = ("job.yml",)
USES = re.compile(r"^\s*(?:-\s+)?uses:\s*(\S+)")
PINNED = re.compile(r"^[\w.-]+/[\w./-]+@[0-9a-f]{40}$")
SHA256 = re.compile(r"^\s*SCCACHE_SHA256:\s*([0-9a-f]{64})\s*$", re.M)


def steps_of(text: str) -> list[tuple[str, str]]:
    """The steps of a workflow: the name of each (or its first line) and its text.

    The steps of every job are in the one list: a line of a job itself (its name, its matrix, its
    `needs`) is not a step and is passed over, so that a workflow of several jobs (the parts and the
    check that waits for them) is read as a whole.
    """
    steps: list[list[str]] = []
    for line in text.split("\n"):
        if re.match(r"^      - ", line):
            steps.append([line])
        elif steps and (line.startswith("        ") or not line.strip()):
            steps[-1].append(line)
        elif steps and not line.startswith(" "):
            break
    result = []
    for lines in steps:
        name = next(
            (m.group(1) for m in (re.match(r"^\s*(?:-\s+)?name:\s*(.*)$", x) for x in lines) if m), lines[0].strip()
        )
        result.append((name, "\n".join(lines)))
    return result


def check_permissions(name: str, text: str) -> list[str]:
    """Rule 5. The text is cut at each line that is indented by two spaces and ends in a colon, with or without a
    comment after it: a job's id."""
    problems = []
    parts = re.split(r"^  ([\w-]+):[ \t]*(?:#.*)?$", text, flags=re.M)
    for job, body in zip(["", *parts[1::2]], parts[0::2]):
        code = "\n".join(line.split("#")[0] for line in body.split("\n"))
        if not re.search(r"\bactions:\s*['\"]?write|\bwrite-all\b", code):
            continue
        condition = next((x for x in code.split("\n") if re.match(r"^    if:", x)), "")
        if not (
            name in CACHED
            and job.endswith("-store-prune")
            and "github.event_name == 'push'" in condition
            and "github.ref == 'refs/heads/dev'" in condition
            and not any(word in condition for word in ("||", "always()", "pull_request"))
        ):
            problems.append(
                f'{name}, job "{job or "(all)"}": `actions: write` is only for a `-store-prune` job that runs '
                "for a push to dev"
            )
    return problems


def check_save_condition(where: str, step: str) -> list[str]:
    """What may write something that later runs read: only a push to dev."""
    problems = []
    condition = next((x for x in step.split("\n") if re.match(r"^\s+if:", x)), "")
    if "github.event_name == 'push'" not in condition or "github.ref == 'refs/heads/dev'" not in condition:
        problems.append(
            f"{where}: an upload of a store must run only for `github.event_name == 'push'` and "
            "`github.ref == 'refs/heads/dev'`"
        )
    if "pull_request" in condition:
        problems.append(f"{where}: the condition of a store's upload must not name a pull request")
    if "||" in condition or "always()" in condition:
        problems.append(
            f"{where}: the condition of a store's upload must be a plain `&&` of its tests (no `||`, no `always()`)"
        )
    return problems


def check_parts(source: str, parts_source: str, files: dict[str, str]) -> list[str]:
    """Rule 6: every part has a store, and its workflow fetches and uploads it."""
    script: dict = {"__name__": "build_store"}
    exec(compile(source, STORE_SCRIPT, "exec"), script)
    parts: dict = {"__name__": "builds_needed"}
    exec(compile(parts_source, PARTS_SCRIPT, "exec"), parts)
    problems = []
    for system, rows in parts["PARTS"].items():
        name = f"build-{system}.yml"
        for row in rows:
            if script["STORES"].get(f"{system}-{row['group']}") != name:
                problems.append(f"{STORE_SCRIPT}: the part `{row['group']}` of {name} has no store")
        steps = [step for _, step in steps_of(files.get(name, ""))]
        fetch = f"etc/ci/build_store.py fetch {system}-${{{{ github.job }}}}"
        if not any(fetch in step and not re.search(r"^\s+if:", step, re.M) for step in steps):
            problems.append(f"{name}: no step, without an `if:`, fetches the part's own store")
        upload = f"name: sccache-store-{system}-${{{{ github.job }}}}\n"
        if not any(upload in step + "\n" and "actions/upload-artifact@" in step for step in steps):
            problems.append(f"{name}: no step uploads the part's own store")
        for step in steps:
            packs = re.search(r"^\s+id:\s*pack\s*$", step, re.M) or "name: sccache-store-" in step
            if packs and re.search(r"^\s+if:.*\b(?:matrix\.|github\.job)", step, re.M):
                problems.append(f"{name}: a store is packed and uploaded by every part (its `if:` names no part)")
    return problems


def check_store_script(source: str) -> list[str]:
    """Rule 6, the reading side: run the script's choice of a store against made-up runs. Only the store of a push
    to dev of this repository, made by the build workflow itself, may be chosen."""
    good = {"id": 1, "event": "push", "head_branch": "dev", "head_repository": {"full_name": "o/r"}}
    wrong = {
        "a run of a pull request": {"event": "pull_request"},
        "a run of another branch": {"head_branch": "x"},
        "a run of another repository": {"head_repository": {"full_name": "x/r"}},
        "a run of another workflow": {"path": ".github/workflows/x.yml"},
    }
    script: dict = {"__name__": "build_store"}
    exec(compile(source, STORE_SCRIPT, "exec"), script)

    def chosen(store: str, run: dict) -> bool:
        def api(arguments):
            if "/workflows/" in arguments[-1]:
                return 0, json.dumps({"workflow_runs": [run]}), ""
            artifact = {"id": 2, "name": f"sccache-store-{store}", "expired": False}
            listed = "/runs/1/artifacts" in arguments[-1] or "/actions/artifacts?name=" in arguments[-1]
            return 0, json.dumps({"artifacts": [artifact] if listed else []}), ""

        return script["newest"](store, "o/r", api) is not None

    problems = []
    for store, workflow in script["STORES"].items():
        made = {**good, "path": f".github/workflows/{workflow}"}
        if not chosen(store, made):
            problems.append(f"{STORE_SCRIPT}: the {store} store of a push to dev is not chosen")
        for what, change in wrong.items():
            if chosen(store, {**made, **change}):
                problems.append(f"{STORE_SCRIPT}: the {store} store of {what} would be unpacked")
    return problems


def check_workflow(name: str, text: str) -> list[str]:
    problems = check_permissions(name, text)
    reader = name in READERS
    cached = name in CACHED or reader
    for step_name, step in steps_of(text):
        where = f'{name}, step "{step_name}"'
        for line in step.split("\n"):
            match = USES.match(line)
            if not match:
                continue
            action = match.group(1)
            if not PINNED.match(action):
                problems.append(f"{where}: `{action}` is not pinned to a full commit")
            if action.startswith("actions/cache"):
                problems.append(f"{where}: no workflow uses the cache action, a part has a store (`{action}`)")
            if action.startswith("actions/upload-artifact@") and "sccache-store-" in step:
                if reader:
                    problems.append(f"{where}: {name} fetches a store and must never upload one")
                problems += check_save_condition(where, step)
            if action.startswith("actions/checkout@") and "persist-credentials: false" not in step:
                problems.append(f"{where}: the checkout must have `persist-credentials: false`")
    # A job takes artifacts of its own run only. Another run's could be a pull request's: the stores are
    # fetched by STORE_SCRIPT, which chooses the run.
    for word in ("run-id:", "github-token:", "gh run download", "/artifacts"):
        if word in text:
            problems.append(f"{name}: `{word}`: only {STORE_SCRIPT} takes an artifact of another run")
    if "secrets." in text:
        problems.append(f"{name}: a workflow of the checks gives a secret to a step (`secrets.`)")
    if cached:
        sums = SHA256.findall(text)
        if not sums or "sha256sum -c" not in text and "Get-FileHash" not in text:
            problems.append(
                f"{name}: sccache must have a SHA-256 sum (`SCCACHE_SHA256`) that is checked before it is unpacked"
            )
    else:
        for word in ("sccache", "SCCACHE", "RUSTC_WRAPPER", "CCACHE"):
            if word in text:
                problems.append(f"{name}: `{word}` is in a workflow that must read no cache")
    return problems


def check_all(files: dict[str, str]) -> list[str]:
    problems = []
    for name in sorted(files):
        if name not in (STORE_SCRIPT, PARTS_SCRIPT):
            problems += check_workflow(name, files[name])
    missing = [script for script in (STORE_SCRIPT, PARTS_SCRIPT) if script not in files]
    problems += [f"{script}: the file is missing" for script in missing]
    if not missing:
        problems += check_store_script(files[STORE_SCRIPT])
        problems += check_parts(files[STORE_SCRIPT], files[PARTS_SCRIPT], files)
    for name in CACHED + READERS:
        if name not in files:
            problems.append(f"{name}: the file is missing")
    if "release-build.yml" not in files:
        problems.append("release-build.yml: the file is missing")
    return problems


def read(root: str) -> dict[str, str]:
    folder = os.path.join(root, WORKFLOWS)
    files = {}
    for name in sorted(os.listdir(folder)):
        if name.endswith((".yml", ".yaml")):
            with open(os.path.join(folder, name), encoding="utf-8") as file:
                files[name] = file.read()
    for name in (STORE_SCRIPT, PARTS_SCRIPT):
        script = os.path.join(root, name)
        if os.path.exists(script):
            with open(script, encoding="utf-8") as file:
                files[name] = file.read()
    return files


def self_test(files: dict[str, str]) -> list[str]:
    """Break the workflows and the store's script, in memory; each must be found. Returns what was not."""
    linux, windows, release = files["build-linux.yml"], files["build-windows.yml"], files["release-build.yml"]
    job = files["job.yml"]
    checkout = re.search(r"uses: actions/checkout@\S+", release)
    cache = "uses: actions/cache/restore@55cc8345863c7cc4c66a329aec7e433d2d1c52a9"
    if not checkout:
        return ["the self-test needs a checkout in the release build"]
    prune_test = (
        "github.ref == 'refs/heads/dev' }}\n    runs-on: ubuntu-24.04\n    timeout-minutes: 5\n    permissions:"
    )
    after = prune_test.partition(" }}")[1] + prune_test.partition(" }}")[2]
    mutations = {
        "`actions: write` for every job of a build": {
            "build-linux.yml": linux.replace("  contents: read", "  contents: read\n  actions: write", 1)
        },
        "a job that deletes stores with no test of the branch": {
            "build-linux.yml": linux.replace(prune_test, "needs.x" + after)
        },
        "`actions: write` for the first job": {
            "build-linux.yml": linux.replace("  changes:\n", "  changes:\n    permissions:\n      actions: write\n", 1)
        },
        "a job that deletes stores with no test of the event": {
            "build-linux.yml": linux.replace("github.event_name == 'push' && " + prune_test, prune_test)
        },
        "a job that deletes stores also for a pull request": {
            "build-linux.yml": linux.replace(prune_test, "github.ref == 'refs/heads/dev' || true" + after)
        },
        "a job that deletes stores in the release build": {
            "release-build.yml": release
            + "\n  x-store-prune:\n    if: ${{ github.event_name == 'push' && github.ref == 'refs/heads/dev' }}\n"
            + "    permissions:\n      actions: write\n"
        },
        "`actions: write` for a job with a comment after its id, behind a job that deletes stores": {
            "build-linux.yml": linux.replace(
                "\n  linux:\n", "\n  x: # a comment\n    permissions:\n      actions: write\n\n  linux:\n", 1
            )
        },
        "`write-all` in the release build": {
            "release-build.yml": release.replace("jobs:", "permissions: write-all\n\njobs:", 1)
        },
        "the cache action": {"build-linux.yml": linux.replace("    steps:\n", f"    steps:\n      - {cache}\n", 1)},
        "an action pinned to a tag": {
            "build-windows.yml": re.sub(r"(actions/upload-artifact@)[0-9a-f]{40}", r"\1v7", windows)
        },
        "a cache in the release build": {
            "release-build.yml": release.replace(checkout.group(0), checkout.group(0) + "\n      - " + cache)
        },
        "sccache switched on in the release build": {
            "release-build.yml": release.replace("jobs:", "env:\n  RUSTC_WRAPPER: sccache\n\njobs:", 1)
        },
        "a secret given to a step": {
            "build-linux.yml": linux.replace("steps:", "steps:\n      - run: echo ${{ secrets.TOKEN }}", 1)
        },
        "a store uploaded by the job started by hand": {
            "job.yml": job
            + "\n      - name: Upload\n"
            + "        if: ${{ github.event_name == 'push' && github.ref == 'refs/heads/dev' }}\n"
            + "        uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9\n"
            + "        with:\n          name: sccache-store-linux-unit\n"
        },
        "no sum for sccache": {
            "build-windows.yml": re.sub(r"SCCACHE_SHA256: [0-9a-f]{64}", "SCCACHE_SHA256: none", windows)
        },
    }
    upload = re.search(r"if: \$\{\{ [^\n]*steps\.pack\.outcome == 'success' \}\}", linux)
    if not upload:
        return ["the self-test cannot find the condition of the store's upload in build-linux.yml"]
    for what, old, new in (
        ("a store uploaded with no test of the event", "github.event_name == 'push' && ", ""),
        ("a store uploaded with no test of the branch", " && github.ref == 'refs/heads/dev'", ""),
        ("a store uploaded also for a pull request", " }}", " || github.event_name == 'pull_request' }}"),
    ):
        mutations[what] = {"build-linux.yml": linux.replace(upload.group(0), upload.group(0).replace(old, new))}
    windows_upload = re.search(r"if: \$\{\{ [^\n]*steps\.pack\.outcome == 'success' \}\}", windows)
    if not windows_upload:
        return ["the self-test cannot find the condition of the store's upload in build-windows.yml"]
    for what, old, new in (
        ("a Windows store uploaded with no test of the event", "github.event_name == 'push' && ", ""),
        ("a Windows store uploaded with no test of the branch", " && github.ref == 'refs/heads/dev'", ""),
        ("a Windows store uploaded also for a pull request", " }}", " || github.event_name == 'pull_request' }}"),
    ):
        broken = windows_upload.group(0).replace(old, new)
        mutations[what] = {"build-windows.yml": windows.replace(windows_upload.group(0), broken)}
    for what, step in (
        ("an artifact of a run by its number", "      - with:\n          run-id: 1"),
        ("an artifact of a run with `gh`", "      - run: gh run download 1"),
        ("an artifact by the API", "      - run: gh api repos/o/r/actions/artifacts/1/zip"),
    ):
        mutations[what] = {"build-linux.yml": linux.replace("    steps:\n", f"    steps:\n{step}\n", 1)}
    for what, name, old, new in (
        ("a part with no store", STORE_SCRIPT, '"engines", "pages"', '"engines"'),
        ("a new part with no store", PARTS_SCRIPT, '{"group": "pages",', '{"group": "new",'),
        ("a part that does not fetch its store", "build-windows.yml", "fetch windows-${{", "fetch windows-boa ${{"),
        (
            "a store fetched only by one part",
            "build-linux.yml",
            "(etc/ci/build_store.py)\n",
            "(etc/ci/build_store.py)\n        if: ${{ github.job == 'boa' }}\n",
        ),
        (
            "a store packed only by one part",
            "build-linux.yml",
            "id: pack\n        if: ${{ ",
            "id: pack\n        if: ${{ github.job == 'boa' && ",
        ),
        (
            "a store under one name for all",
            "build-linux.yml",
            "sccache-store-linux-${{ github.job }}",
            "sccache-store-linux-boa",
        ),
    ):
        mutations[what] = {name: files[name].replace(old, new, 1)}
    store = files[STORE_SCRIPT]
    for what, old, new in (
        ("a store of any event", 'run.get("event") == "push"', "True"),
        ("a store of any branch", 'run.get("head_branch") == DEV', "True"),
        (
            "a store of any repository",
            '(run.get("head_repository") or {}).get("full_name") == repository',
            "True",
        ),
        ("a store of any workflow", 'run.get("path") == f".github/workflows/{workflow}"', "True"),
        ("a store of a run that is not asked about", "or not trusted(run, repository, workflow):", "or False:"),
    ):
        mutations[what] = {STORE_SCRIPT: store.replace(old, new)}
    missed = []
    for what, changed in mutations.items():
        if all(files[name] == text for name, text in changed.items()):
            missed.append(f"{what}: the self-test did not change anything (it needs updating)")
            continue
        if not check_all({**files, **changed}):
            missed.append(f"{what}: the check did not fail")
        else:
            print(f"self-test: {what}: the check fails, as it should")
    return missed


def main() -> int:
    arguments = [a for a in sys.argv[1:] if a != "--self-test"]
    root = arguments[0] if arguments else DEFAULT_ROOT
    files = read(root)
    if "--self-test" in sys.argv:
        problems = check_all(files)
        if problems:
            print("The workflows must pass before they can be broken on purpose:")
            print("\n".join(problems))
            return 1
        missed = self_test(files)
        if missed:
            print("\n".join(missed))
            return 1
        print("self-test: all the mutations were found")
        return 0
    problems = check_all(files)
    if problems:
        print("The build cache rules of docs/checks.md are broken:")
        print("\n".join(f"  {p}" for p in problems))
        return 1
    print(
        "The build cache rules hold: pinned actions, a store uploaded only by a push to dev, "
        "no cache in the release build, a store for every part."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
