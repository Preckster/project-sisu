<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Automated checks and branch protection

Every pull request to `dev` or `main` of `preck-dev/project-sisu` is checked for code style, for dependencies and their licences, for a sign-off on each commit, for Rust lints, and for whether the browser builds and passes its tests on Linux and on Windows. The same checks run again on every push to `dev` or `main`. Pull requests land on `dev`, and `main` moves only at a release, which is a pull request from `dev` into `main` (`docs/decisions/0002-dev-and-main.md`). This page says what each check does, how to run the same thing on your own machine, how long they take, and which branch protection settings make them binding.

The workflows follow `docs/decisions/0001-servo-fork-layout.md`, section 6 ("What must be true before #4 adds our workflows" and "What our checks are built from"), and `docs/decisions/0002-dev-and-main.md` for the two branches. The three build and test workflows began with issue #16; how to build by hand is in [building.md](building.md).

## The checks

The rulesets of `dev` and `main` require 15 checks, one for each job of these six workflows ([The required checks](#the-required-checks) has the names).

| Workflow | Workflow file | What it looks at | Typical run time |
| --- | --- | --- | --- |
| `Style` | `.github/workflows/style.yml` | Listed below the table | 2 min 10 s |
| `Dependencies` | `.github/workflows/dependencies.yml` | Licences, banned crates, security advisories and sources of every crate in `Cargo.lock`; that no code that a content process on Windows could reach calls `OpenProcess`; that every crate that can bring C, C++ or assembly into a program is on a list; and that the three licence pages are what `cargo-about` writes for the current `Cargo.lock` | 6 min 50 s (1 min 15 s of it before the licence pages; the pages add 5 min 30 s, see [Dependencies](#dependencies)) |
| `Sign-off` | `.github/workflows/sign-off.yml` | The commit messages of the pull request | 10 s |
| `Clippy` | `.github/workflows/clippy.yml` | Rust's lints (`./mach clippy`) over the whole workspace, and over our own crates with their tests | 8 min, and about 3 min more for our crates and their tests |
| `Linux build and test` | `.github/workflows/build-linux.yml` | A debug build of servoshell on Ubuntu, its smoke test, the script tests and the unit tests, and the same page rendered by a build of it on Boa, in five parts that run at the same time, each a check | 18 to 22 min (about 41 before issue #477) |
| `Windows build and test` | `.github/workflows/build-windows.yml` | Listed below the table; four parts, each a check | 17 to 24 min (about 41 before issue #477) |

What `Style` looks at:

- Servo's tidy lints
- the formatting of Rust, Python and TOML files
- the lists of files that call the JavaScript engine directly
- the contrast of the window's colours
- the claims the documents make about screen readers
- the licence header on every file of ours
- that only one module opens connections to other computers

What `Windows build and test` looks at:

- A debug build of servoshell on Windows (without GStreamer)
- its smoke test and the unit tests
- the build-check pages rendered by a build of it on Boa
- in four parts that run at the same time

A check has the `name:` of its job.
`Style`, `Dependencies`, `Sign-off` and `Clippy` are one job each (`Clippy` passes without linting when nothing needed building, [Documents only](#documents-only)).
`Linux build and test` and `Windows build and test` are names of workflows and not of checks: each is a first job that says what has to be built (`Linux changed files`, `Windows changed files`) and the **parts that run at the same time** ([The parts of the two build workflows](#the-parts-of-the-two-build-workflows), issue #477), and each of these jobs is required by its own name.
A push to a pull request takes 15 runners (Linux 6, Windows 5, `Clippy` 1, and the three others), and a change of documents only takes 6 (the two first jobs, `Clippy`, and the three others).
Do not rename a job without changing the rulesets with it.

None of the six workflows has a `paths:` filter. A required check that a filter skips never reports, and a pull request that waits for it can never be merged. They therefore run on every pull request, whatever it changes, a change to documents included. For a pull request that changes only documents, the parts are skipped, which counts as passed, and `Clippy` passes without linting ([Documents only](#documents-only)).
A draft runs only part of the two builds, and its first jobs have other names, so it never counts as checked ([Drafts](#drafts)).

These other workflows are **not** among the six and make no required check:

- `.github/workflows/release-build.yml`: it does not run for pull requests or pushes, only when a release is published (or by hand), and it attaches a Windows zip of the browser window to that release ([Releases](#releases)).
- `.github/workflows/codeql.yml`: it scans the code once a week ([Code scanning](checks/code-scanning.md#code-scanning)).
- `.github/workflows/windows-start-loop.yml`: it is started by hand ("The start loop" under [What every workflow has in common](#what-every-workflow-has-in-common)).
- `.github/workflows/job.yml`: it is started by hand too and runs one script of a branch ([Jobs by hand](#jobs-by-hand)).
- `.github/workflows/windows-lockdown.yml` (issue #944): it runs `cargo test -p preck-process` on `windows-11-arm` and `windows-2025`, so that the pieces of the Windows lockdown are shown on Windows 11 and Windows Server 2025 beside the Windows Server 2022 of the Windows check. It runs for a pull request into `dev` or `main` that changes `preck/process/` or the workflow itself, and at no other time. Windows 10 has no runner and is tried by a person.

### Style

#### The steps of the Style check

Each step of `.github/workflows/style.yml` has one item here, under the name it has there, in the order of the workflow. No step is counted or numbered on this page, so that a pull request that adds a step adds its own item and changes no other line. `etc/ci/check_checks_doc.py` fails if a step has no item or an item has no step.

- `Check out the code`: the commit that is checked, without the token in its git settings.
- `Direct use of the JavaScript engine (etc/ci/check_engine_calls.py)`: the lists of files that call the engine directly (below).
- `Tests listed in docs/checks.md (etc/ci/check_checks_doc.py)`: this page and the workflows agree about the tests of each crate and about this list (below).
- `Colours and sizes of the window (etc/ci/check_palette.py)`: the contrast and the sizes in the window's palette (below).
- `Claims about screen readers (etc/ci/check_accessibility_claims.py)`: what the documents claim about screen readers (below).
- `Licence header on every file of ours (etc/ci/check_licence_headers.py)`: the licence header (below).
- `Tests of the binding generator (components/script_bindings/codegen/tests)`: its output against golden files (below).
- `Wait for a server of a check (etc/ci/wait_for_server.py)`: the tests of the wait for [the servers that a check starts](#the-servers-that-a-check-starts).
- `Rules of the build cache (etc/ci/check_build_cache.py)`: what the workflows may do with the build cache (below).
- `Tests of the runner of a job started by hand (etc/ci/job_run.py)`: see [Jobs by hand](#jobs-by-hand).
- `Tests of the clean-up of the branches of jobs (etc/ci/job_branches.py)`: which branches of jobs are deleted, see [Jobs by hand](#jobs-by-hand).
- `Tests of the check of a release's tag (etc/ci/check_release_version.py)`: the tag against the version of the program, see [Releases](#releases).
- `Tests of the check of the legal texts (etc/ci/check_legal_texts.py)`: what a release build runs so that no build shows the first-run screen by default while its legal wording is still to be written, see [Releases](#releases) and [the first-run screen](design/first-run.md#52-the-rules) (rule FN9). The screen is off by default until a lawyer and the owner have approved the texts (#172).
- `Tests of the list of retried tests (etc/ci/flaky_tests.py)`: what names the tests that passed only on a retry in the two build workflows.
- `Tests of the runs of the smoke test side by side (etc/ci/smoke_runs.py)`: what runs the runs of the headless smoke test at the same time (below): that they do run at the same time, that a failed run and one that does not end fail the step, and that no output is lost.
- `Documents that a build or a test reads (etc/ci/builds_needed.py)`: such a document does not count as [documents only](#documents-only).
- `No second door to the network (etc/ci/check_one_door.py)`: only one module opens connections (below).
- `No test that never runs (etc/ci/check_unit_tests_run.py)`: no test is written where it is never compiled (below).
- `Every multiprocess test is in the list (etc/ci/check_multiprocess_tests.py)`: no test of the engine with content processes is left out of its program (below).
- `Tests of the check for security releases (etc/ci/security_releases.py)`: the program that a scheduled job runs (below).
- `The address of the repository (etc/ci/check_repository_address.py)`: no file names the address the repository had before (below).
- `Tests of the check of the build-check pictures (etc/ci/test_check_page.py)`: what the Boa part does when [a picture differs](checks/style-steps.md#the-build-check-pictures-test) (below).
- `Install uv, taplo and cargo-deny`: the tools that `./mach test-tidy` needs ("How the runner is prepared", below).
- `Install the Rust toolchain named in rust-toolchain.toml`: with `rustfmt` only.
- `Fetch the crates, tried twice (etc/ci/cargo_fetch.py)`: before the next step needs them ([Downloads that break off](#what-every-workflow-has-in-common)).
- `Tidy and formatting (./mach test-tidy)`: Servo's tidy lints and the formatting (below).

#### What the steps do

What each step does, and how to run the checks yourself: [What the steps do](checks/style-steps.md). The items above that say "(below)" are explained there; the one about screen readers is here, because the check of those claims allows its words on this page only.

**What the documents claim about screen readers.** The step is `python3 etc/ci/check_accessibility_claims.py --self-test` and then `python3 etc/ci/check_accessibility_claims.py` (issue #159). It reads the documents and the source the project wrote itself (the README, the roadmap, `docs/`, `preck/`, `etc/` and `.github/`, not Servo's pages and not the licence texts), with the `python3` of the runner and in a fraction of a second, and does two things. (1) It looks for the claims that [section 8 of the study of what a page gives a screen reader](design/accessibility-page-content.md#8-how-honest-a-claim-can-be) says would be untrue while pages cannot be read or filled in: "screen-reader ready", the word "accessible", and "works with" followed by the name of a screen reader. Every place where one is found has to be covered by a line of `etc/ci/accessibility_claims_allowed.txt`, which names the file, the words of the line and why it is not a claim about pages (a quotation, the title of another project's issue, the sentence that says the claim would be untrue). A new use fails until it is argued for, and a line that covers nothing any more fails, so the list shrinks with the text. (2) It reads the statement of what works, the paragraph of section 8, and fails if it is not word for word in the README, in `docs/shell.md` and in `docs/design/accessibility-route.md`, or if the note for the monthly merge (the head of the expected file of [the page census](checks/build/linux.md#the-page-census)) does not name each of those places and the source. `--self-test` tries both on made-up input. **Run it yourself**, from the root of any checkout: `python3 etc/ci/check_accessibility_claims.py`.

### Dependencies

`cargo deny` with `deny.toml` (licences, banned crates, advisories, sources), the licence pages, and no `OpenProcess` where a content process could reach it. Run it here:

```sh
cargo deny --locked --all-features check
python3 etc/ci/licence_pages.py check
python3 etc/ci/check_no_openprocess.py
```

What it does in full, and why: [Dependencies](checks/dependencies.md).

**No new C or C++ unseen.** The step is `python3 etc/ci/check_native_code.py` (after its own `--self-test`; issue #1244). What is left of other languages in the programs, and what is to replace it, is in [design/rust-swaps.md](design/rust-swaps.md).

- **What it reads.** It asks Cargo (`cargo tree --locked`) which crates `preck-shell`, `servoshell` and `servoshell` on Boa are built from, on Windows and on Linux, with the features of a published build. Build dependencies and procedural macros are left out: they run on the build machine.
- **What it looks for.** A crate with a build script that has a compiler of C or C++ (`cc`, `cmake` and the like) as a build dependency, that carries C, C++, assembly or a compiled library, that has a `links` key, or whose build script can have a library linked (`rustc-link-lib` is in its source).
- **The list.** Each such crate has a line in `etc/ci/native_code.txt`: its kind (`compiled`, `system` or `rust`), the builds that it is in, and what it is.
- **When it fails.** A crate has no line; a crate is in other builds than its line says; a line has no crate any more; or a crate of the kind `compiled` in a build of today is not named in [licences-native.md](licences-native.md). The message names the crate and the signs. Read its build script, and leave the crate out if you can. If not, give it a line, and say in the pull request why it is needed.
- **What it does not see.** Whether a crate on the list compiles more than it did (a new version, or a feature such as `log` of `wayland-backend`), assembly written inside Rust (`asm!`), libraries that a program opens by name while it runs, and libraries that a crate links without one of the signs: with `#[link]` in its Rust code, or through `pkg-config` in its build script. Four crates of today have such a build script and no `links` key: `wayland-sys`, `khronos-egl`, `tiny-xlib` and `smithay-client-toolkit`. What they can link are libraries of the system.
- **Run it yourself**, in a checkout whose crates Cargo has fetched (`cargo fetch --locked`): `python3 etc/ci/check_native_code.py`. It takes under half a minute.

### Sign-off

Every commit that a pull request adds needs a `Signed-off-by` line, as `git commit -s` writes it. See the lines of your commits here (the page has the loop that judges them as the check does):

```sh
git log origin/dev..HEAD --format='%h %s%n%(trailers:key=Signed-off-by)'
```

What it does in full, and why: [Sign-off](checks/sign-off.md).

### Clippy

Rust's linter on the whole workspace and on our crates with their tests, with each warning an error, and checks that the builds on Boa and without content processes still compile. Run it here:

```sh
./mach clippy --locked -- -- --deny warnings
./mach clippy --locked --all-targets -p preck-broker -- -- --deny warnings  # one of our crates, with its tests
```

What it does in full, and why: [Clippy](checks/clippy.md).

### Documents only

A pull request into `dev` that changes only documents that no build or test reads skips the builds. Exactly when: [Documents only](checks/documents-only.md).

### Drafts

**Why (issue #1120).** A draft needs to know whether it compiles and whether its tests pass, and not yet everything on both systems. On 24 December 2026 at 09:57, 38 of the 66 Linux and Windows builds that ran or waited were for drafts, and finished pull requests waited behind them.

**What a draft runs.** For a draft pull request into `dev`:

- `Style`, `Dependencies`, `Sign-off` and `Clippy`, whole;
- on Linux the parts `build` (the build, the smoke tests and the window) and `unit`; the parts `engines`, `pages` and `boa` and the comparison of the two builds' pictures are left out;
- on Windows the part `unit`, and only if the change concerns Windows. With it goes `window` for a change in `preck/shell` or `preck/uia-check`, and `build` for one in another crate under `preck/`, because the unit tests of our own crates are steps of those parts. If nothing concerns Windows, no Windows part runs.

A change **concerns Windows** when a changed file is `Cargo.toml`, `Cargo.lock` or `rust-toolchain.toml` of the root, `build-linux.yml` or `build-windows.yml`, a `.ps1` file, or has `windows` in its path; when it is Rust that chooses code by the system (`cfg(windows)`, `cfg(unix)`, `target_os = "windows"` or `"linux"`, `target_family`, `windows_sys`, `winapi`), before or after the change; or when its crate is built differently by system (its `Cargo.toml` has a `[target.…]` section for one, or its `build.rs` chooses code by the system). It is a guess from the text: what it misses is found when the pull request is marked ready.

The rule is `etc/ci/builds_needed.py`, which also holds the list of the parts.

**The required checks do not pass from a short run.** In a short run the first job of each build workflow has another name: `Linux changed files (draft)` and `Windows changed files (draft)`. The rulesets require the names without `(draft)`, which the head of such a run does not have at all: GitHub shows them as expected and not reported.

**The whole.** Marking the pull request ready runs everything on the same head (`ready_for_review`). A draft gets the whole with the label `full-checks`: adding it starts the builds again (`labeled`), and every later push runs the whole while the label is there. From a command line: `gh api repos/preck-dev/project-sisu/issues/<number>/labels -f 'labels[]=full-checks'`. GitHub cannot start a workflow for one label only, so adding any other label to a pull request starts its two build workflows again too (and cancels the runs in progress). Taking the label off starts nothing.

A short run that is cancelled this way before it ended, by marking the draft ready or by a label, leaves failed or cancelled checks on the head, some under the unevaluated text of their job's `name:` (`needs.changes…`). None of them is a required name; the checks of the new run are the ones that count.

Pushes to `dev` and `main` and pull requests into `main` run everything.

### The parts of the two build workflows

Which part runs what, and how to add a test step: [The parts of the two build workflows](checks/build/parts.md).

### The required checks

**Why (issue #592).** Each build workflow used to end in a job of the workflow's name that waited for the parts and was the one required. It ran for some seconds, and stood at the end of the queue for a runner for 10 to 40 minutes. With the parts required by their own names, GitHub works out the result itself and no job waits for another. A commit status reported by the last part was not taken: it needs a right to write statuses in a job that runs the pull request's code.

These are the 15 names that the rulesets of `dev` and `main` require. `etc/ci/check_checks_doc.py`, a step of `Style`, fails if this list and the names in the workflows differ.

- `Clippy`
- `Dependencies`
- `Sign-off`
- `Style`
- `Linux changed files`
- `Linux part (build, smoke tests, window)`
- `Linux part (engine tests)`
- `Linux part (page tests)`
- `Linux part (servoshell on Boa)`
- `Linux part (unit tests)`
- `Windows changed files`
- `Windows part (browser window, UI Automation)`
- `Windows part (build, smoke tests, crates)`
- `Windows part (servoshell on Boa)`
- `Windows part (unit tests)`

**How they hold.**

- A job that GitHub skips counts as passed. So a part that the run does not want (documents only) passes under its own name, and the two `changed files` jobs must be required: without them, a first job that failed would skip every part and all of them would pass.
- A failed or cancelled job does not pass.
- In a draft the two `changed files` jobs have the names `... (draft)`, so the required name is missing until the whole run is there, although the parts that a short run leaves out show as skipped. For a moment after a pull request is marked ready, the new `changed files` job can have passed while GitHub has not yet made the checks of the parts and the skipped ones of the short run still stand. `Clippy`, which runs again too and takes minutes, is not green in that moment.
- Each of the two Linux parts that renders the build-check page hands on its pictures and then looks for the other's, so the later one compares them.

**Changing the rulesets**, for the owner or the orchestrator, when a name in the list changes. The new name has to be on `dev` with its job first. A pull request whose last run is older than the job can lack the name (a change of documents only, or a draft): close it and open it again. Run from the root of an up-to-date checkout of `dev`; the first block writes nothing to GitHub.

```sh
sed -n '/^### The required checks$/,/^### Linux build and test$/p' docs/checks.md | sed -n 's/^- `\([^`]*\)`$/\1/p' |
  jq -R '{context: ., integration_id: 15368}' | jq -s . > checks.json
test "$(jq length checks.json)" = 15 || echo 'STOP: the list is not whole'
for id in 29120974 29118210; do
  gh api repos/preck-dev/project-sisu/rulesets/$id |
    jq '{name, target, enforcement, bypass_actors, conditions, rules}' > before-$id.json
  jq --slurpfile checks checks.json '(.rules[] | select(.type == "required_status_checks") | .parameters.required_status_checks) = $checks[0]' before-$id.json > after-$id.json
  diff before-$id.json after-$id.json
done
```

Read the two differences: only the list of names may differ. Then, in the same folder (running the block above again after this would overwrite the way back):

```sh
for id in 29120974 29118210; do
  gh api --method PUT repos/preck-dev/project-sisu/rulesets/$id --input after-$id.json
done
```

**The way back**, to the names before the change: `gh api --method PUT repos/preck-dev/project-sisu/rulesets/<id> --input before-<id>.json`, for both ids. A name in that list that no workflow makes any more never reports, and nothing could be merged.

### Linux build and test

Every step of the Linux check and how to run it yourself: [Linux build and test](checks/build/linux.md).

### Windows build and test

Every step of the Windows check and how to run it yourself: [Windows build and test](checks/build/windows.md).

### The Windows tree of the browser window

What `uia-dump` compares, and what to do when it fails: [The Windows tree of the browser window](checks/build/windows-tree.md).

### The Windows download

A push to `dev` offers the programs of the Windows build as a download, for testers. What is in it and how it is checked: [The Windows download](checks/windows-download.md).

### Releases

`release-build.yml` builds a published release and attaches the download to it. How: [Releases](checks/releases.md).

### Tests of each crate

`./mach test-unit --features <list>` passes the list on to Cargo, also with `-p`; it does not test the Boa build and says so (issue #848). `./mach check`, `clippy` and `cargo-fix` pass the list on with `-p` as well (issue #907). With `-p` and `boa` they ask for `--no-default-features` too, because the default features stay on otherwise and that would be SpiderMonkey's build. `./mach test-scripts` holds what Cargo is given in these cases, and the filter `size_of::` of the Boa glue step (`python/servo/feature_tests.py`).

A test behind both a system and a feature (for example `cfg(windows)` in a module that a feature compiles) can be missed by every step, and no check looks for this: reading the sources cannot tell, because the two gates can stand in different files, a feature can be on by default or through another package of the same command, and the filter of a step leaves tests out. Telling it for certain means listing the built test programs on both systems with each feature and comparing the lists with what the steps run, which is more builds and a second list to keep, so it is not done. When you add such a test, look for its name in the log of the step on that system.

`./mach test-unit` runs the tests of Servo's crates and covers none of the crates under `preck/`, so each of those has a `cargo test` step of its own in the workflow. This table has one row for each command, in alphabetical order of the command, so that a pull request that adds a test adds a row of its own and does not touch the rows of another. A command is written as the workflow runs it, less `--locked` and `-- --nocapture`. `etc/ci/check_checks_doc.py`, a step of [Style](#style), fails if this table and the `cargo test` steps of `.github/workflows/build-linux.yml` and `build-windows.yml` disagree, in the commands, in the systems or in the order. **To add a test:** add its step to the workflow (where its command falls in the alphabetical order) and one row here, and nothing else on this page.

| Command | Runs on | What it is |
| --- | --- | --- |
| `cargo test --manifest-path ../ipc-channel-fork/Cargo.toml` | Windows | The tests of our fork of `ipc-channel`. More [on its page](checks/tests/ipc-channel-fork.md#cargo-test---manifest-path-ipc-channel-forkcargotoml). |
| `cargo test -p preck-blocker` | Linux and Windows | The content blocker (issue #248, [`design/blocker-lists.md`](design/blocker-lists.md), [decision record 0005](decisions/0005-blocker-library.md)). It builds the matching library, which the build above does not, and runs, with the model's made-up lists and no real one: tests BT1 (the questions of section 5.3, the 29 files of section 7.2 (with the notices part of pull request #256), the seven starts of section 7.3, the files of section 7.4 and the 14 rows of section 9.4), BT4 (a file that fails changes nothing, and one that arrived as named and failed a later check is not asked for twice), BT5 (requests that come in while the lists are being read, made slow, wait, and nothing goes out towards a stopped host) and BT8 (a lists file of the first version, kept in the repository, is read by every later version; a file of a later year with entries, options and rules that this version does not know is read too); the reading of conditions (`!#if`, `!#else`, `!#endif`, which the library takes for comments); and that no source of the crate reaches for the network. BT2 and BT3 are not in this row: BT2 needs the real lists, which may not be shipped yet, and the page test of BT3 has a row of its own, `cargo test -p preck-shell --test blocker_page`. |
| `cargo test -p preck-broker` | Linux and Windows | What the first process checks of what a content process asks for (issue #95, [`design/process-broker.md`](design/process-broker.md)). A check that is taken out of the code fails its own test (section 4 of the design note). One item for each test file [below](#cargo-test--p-preck-broker). |
| `cargo test -p preck-dom-trial --features boa` | Linux | The trial's checks as unit tests (issue #148, [`design/boa-swap/trial-checks.md`](design/boa-swap/trial-checks.md)): a model of the DOM (an event target, a node, an element and a document) written with the real `#[dom_struct]` and `#[derive(JSTraceable)]` on `js::dom`'s own reflector, run in a Boa context with a job executor and host hooks of ours, one test for each area that the phase 0 trial covered: inheritance, wrapper identity, events, collection (also with a collection at every allocation), jobs, realms and proxies. It is Boa only and builds Boa and Wasmtime, so it is a step of its own and not a package of the row for `preck-js` with `--features boa`. `./mach test-unit` does not cover it. It runs on Linux only for now; the Windows job does not build Boa. |
| `cargo test -p preck-fonts-check` | Linux | Holds the font backend of `servo-fonts` to the recorded figures of the FreeType backend. More [on its page](checks/tests/preck-fonts-check.md#cargo-test--p-preck-fonts-check). |
| `cargo test -p preck-headless` | Linux | The unit tests of the headless program, and tests that run it: the licences, and that it still learns how servoshell ended when it was started with `SIGCHLD` ignored (issue #1269). |
| `cargo test -p preck-headless --features engine-makes-no-machine-code` | Linux | The same, built to expect what `smoke --sandbox` expects of an engine that writes no machine code (Boa). |
| `cargo test -p preck-js --no-default-features --features boa` | Linux | The check that nothing in a content process maps executable memory ([below](checks/build/linux.md#no-new-machine-code)). It exists on Linux only, because on Windows it would only skip, so the Windows job does not run it. The job runs it with `--nocapture`, and the row for `cargo test -p preck-js -p preck-js-check --no-default-features --features boa` runs it too, without `--nocapture`; this one is the run that prints the kernel and every check in the log. |
| `cargo test -p preck-js -p preck-js-check -p preck-dom-check --no-default-features --features boa` | Linux | JavaScript engine tests, issue #39, with the stand-in on Boa (`design/boa-swap/stand-in-slice-1.md`): the same test source as the row for `cargo test -p preck-js-check -p preck-dom-check`, built and run once with SpiderMonkey and once with the stand-in on Boa. More [on its page](checks/tests/preck-js.md#cargo-test--p-preck-js--p-preck-js-check--p-preck-dom-check---no-default-features---features-boa). |
| `cargo test -p preck-js -p preck-js-check -p preck-dom-check -p preck-dom-trial --no-default-features --features boa,gc-stress` | Linux | The tests of the row above and the trial's checks, collecting at every allocation. More [on its page](checks/tests/preck-js.md#cargo-test--p-preck-js--p-preck-js-check--p-preck-dom-check--p-preck-dom-trial---no-default-features---features-boagc-stress). |
| `cargo test -p preck-js-check -p preck-dom-check` | Linux | JavaScript engine tests, issue #39, and the model of the DOM structs, issue #142, with SpiderMonkey: the same test source as the row for `cargo test -p preck-js -p preck-js-check -p preck-dom-check --no-default-features --features boa`. Both builds must pass. The packages and features of both commands are repeated in `preck/dom-check/tests/compile_fail.rs` (`OUTER`); change them together. The doc tests of `preck-js-check` (`borrow_rules`, issue 19) run in it as well. `./mach test-unit` covers none of them. They run on Linux only for now; the Windows job does not build Boa. |
| `cargo test -p preck-js-measure` | Linux | The program of the measurement of Boa against SpiderMonkey ([`measurements/boa-vs-spidermonkey.md`](measurements/boa-vs-spidermonkey.md), issue #6), built with SpiderMonkey: the tests run it on small files and check what it reports (`ok`, `threw`, `aborted`, the promise jobs of a file, the stand-in for the page). `./mach test-unit` covers none of them. |
| `cargo test -p preck-js-measure --no-default-features --features boa` | Linux | The same tests with the program built on Boa, so that both engines give the same answers to them. |
| `cargo test -p preck-media` | Linux | The protocol between a content process and its media process and both ends of it (issue #460, section 8.4 of [`design/process-broker/454-media-process.md`](design/process-broker/454-media-process.md)), with a pretended player and no media library: a clip plays from start to end over the real channel; each end refuses what the other may not send (one test for each limit); a frame block is not written before it is done with; a media process that ends or stops answering gives every player an error, and so does a panic of the thread that reads it or a frame in a block that can still be shrunk; what waits for a player is bounded; both ends sleep while there is nothing to do. `tests/starting.rs`: a backend that has its media process started when it is needed does so at the first player and again after one is lost, reports the lost one, gives an error where none can be started, and does not count the time of a start as time without an answer. `tests/sound.rs`: the pipe of the sound, with pretended devices: a flood neither makes the reader wait nor grows its memory; samples in pieces arrive unchanged; a writer that stops gives silence; a muted stream is silent; a device that is missing, goes and comes back; the players of one process are added up; the offset with a device of 200 ms latency. |
| `cargo test -p preck-process` | Linux and Windows | The crate through which every child process is started (issue #90, [`design/process-launch.md`](design/process-launch.md)). One item for each test file [below](#cargo-test--p-preck-process). |
| `cargo test -p preck-process --release --test lockdown_log` | Linux | A release build does not contain that mode (issue #935): neither its lines nor the names of its variables are in a program that has the whole lockdown in it, and a child that is told to log starts and writes nothing. It runs without `sccache`, so that nothing of a release build goes into the build cache; it compiles some 30 small crates, under a minute. |
| `cargo test -p preck-shaping-check` | Linux and Windows | The shaping check of issue #53 ([`design/shaping-harfrust.md`](design/shaping-harfrust.md)). |
| `cargo test -p preck-shell --lib` | Linux and Windows | The unit tests of the browser window that need the feature `window`, which is on by default (issue #848): the keys of the window and of the page, the drawing, the focus ring, the downloads panel and the rest of what is compiled only with the window and the engine. It runs the library's other unit tests a second time. It needs no display. On Linux it is in the part of the page tests, which builds the engine; on Windows in the part of the window, and only there the tests for Windows run. |
| `cargo test -p preck-shell --no-default-features` | Linux and Windows | The unit tests of the browser window's parts that need neither the window nor the engine. One item for each test file [on its page](checks/tests/preck-shell.md#cargo-test--p-preck-shell---no-default-features). |
| `cargo test -p preck-shell --test animating_page` | Linux | The page test of what script animations cost. More [on its page](checks/tests/preck-shell.md#cargo-test--p-preck-shell---test-animating_page). |
| `cargo test -p preck-shell --test blocker_no_tab` | Linux | The page test of the requests that the content blocker could miss. More [on its page](checks/tests/preck-shell.md#cargo-test--p-preck-shell---test-blocker_no_tab). |
| `cargo test -p preck-shell --test blocker_page` | Linux | The page test of the content blocker. More [on its page](checks/tests/preck-shell.md#cargo-test--p-preck-shell---test-blocker_page). |
| `cargo test -p preck-shell --test check_box` | Linux | The tick of the check box of the window's own pages (issue #500, `preck/shell/tests/check_box.rs`). A box is drawn by the software renderer into memory, in an area that scrolls: in view, its tick is in its middle; across the lower edge, nothing of the tick is drawn below the edge. A second frame is then painted over a first one as the window paints it (only what changed), with a scroll bar that goes or comes: the picture is the same as one painted whole, also where the area begins inside a pixel; and a frame like the one before it paints nothing again. It needs no display and no engine. |
| `cargo test -p preck-shell --test check_limit` | Linux | The time limit of a run of the window's program (issues #646 and #701, `preck/shell/tests/check_limit.rs`): a step that hangs on purpose ends the program and is named, and, with the built program, a run for a picture prints its steps from the start on. It needs no display. |
| `cargo test -p preck-shell --test clear_page` | Linux | The page test of clearing cookies, site data and the cache on the engine (issue #358, rules CL1 and CL2 of [`design/ux/history.md`](design/ux/history.md), `preck/shell/tests/clear_page.rs`). The test starts a small server on the loopback address and the engine with no window. The server sets a cookie, a page keeps a value in `localStorage` and in `sessionStorage`, and a page of the same site reads all three into its title; the server writes down the `Cookie` header of every request. After `Engine::clear_cookies_and_site_data` the page reads no cookie and no value, the next request has no `Cookie` header, and the engine lists no data for the site; a cookie that the site sets again is seen again. A resource that the server lets be cached (`Cache-Control: max-age=600`) is asked for once and served from the cache the second time, and asked for again after `Engine::clear_cache`. Last, since nothing is drawn after it, it ends the engine's drawing thread and finds that the window is told within a second (issue #968; the window then says that it has to be started again). The model of the form (the five times, the five boxes, none ticked, what the history keeps of each time) is tested without the engine in `preck/shell/src/history/` and in `tests/history_page.rs`. If it fails, the message says which step; the calls are in `preck/shell/src/engine/clear.rs`. |
| `cargo test -p preck-shell --test downloads_page` | Linux | The page test of downloads on the engine (issue #348, [`design/ux/downloads.md`](design/ux/downloads.md), `preck/shell/tests/downloads_page.rs`). The test starts a server on the loopback address that sends files of known bytes, a piece at a time, and the engine with a page of it. A page that is not a file is a page and nothing is offered. The address of a file (a type the engine cannot show) is a download: the window's download code (`download_manager.rs`) takes it as the window does, the row shows progress before the end, `name.part` is in the folder while it arrives, and the tab stays on its page (rules DL1, DL4 and DL6). When it ends the file has the name and the bytes the server sent, and no `.part` is left. A second file is cancelled while it arrives: the row says so and nothing is left in the folder. A third is paused, and the part file has what the row says; resumed, it asks the server again with a `Range` header from that byte and `If-Range` with the validator, and the finished file, from two requests, has the bytes the server sent (rule DL9). A fourth, which has no validator and whose server cuts the connection in the middle, fails with the words "the connection was cut", offers Retry and not Resume, and after Retry ends with the right bytes under the name that the server gave in `Content-Disposition`. A page with a frame that is sandboxed without `allow-downloads`, whose script goes to a file, is offered nothing, though the server is asked for the file (rule DL1). Two downloads of one name, both started before the first byte of either, are two rows (`same.bin` and `same (1).bin`) and two files with the right bytes (rule DL2). It needs no display, and no network beyond the loopback address. It runs on Linux only: the engine's build for it is the one the window's step has made. |
| `cargo test -p preck-shell --test failure_pages` | Linux | The page test of the engine's side of the broken-site flow (issue #291, sections 5, 6 and 16 of [`design/ux/broken-site.md`](design/ux/broken-site.md), `preck/shell/tests/failure_pages.rs`). The engine does not say that a load failed: it shows a page of its own and reports that the load completed, so the window reads the page (`PageState::failure`, by the page's title and shape). The test starts a small server and a TLS server on the loopback address, and loads, in one engine and one after the other: a plain `http:` page (no failure, and the site button's connection is "this computer"); a host that cannot be found, and a connection that is refused, each of which gives the engine's error page whose reason names no kind, so that `kind_from_words` makes the page "unknown", with the heading "This page could not be loaded" and the engine's words behind "Details"; an address whose certificate expired in 2020 (the files `preck/shell/tests/pages/localhost-cert.pem` and `localhost-key.pem`, made for the test), which gives the engine's page for a certificate and never reaches the server's page; the plain page again, with the failure gone; and a page with two links, of which the one to `mailto:ana@example.org` is refused (`Engine::take_refused` holds the address, and the tab stays on its page, with no load) and the one to a page of the same server loads; and a page with a frame whose own link goes to a `mailto:` address, which is clicked and brings no refusal and no line, because a part of a page that asks for such an address is the page's matter (rule NM8); and a page of which only the first part comes, from which the test goes Back and then Forward, twice: `Engine::is_loading`, which the window's sign for loading reads, is false on the page before and true again on the page that still loads (issue #1245). It needs no display, and no network beyond the loopback address (the host that cannot be found is under `.invalid`, which never resolves). This command runs in `Linux part (page tests)`. The test itself runs in two more places, both with the pages in content processes, as part of `cargo test -p preck-shell --tests --no-fail-fast` (its row below): again in `Linux part (page tests)`, and in `Windows part (browser window, UI Automation)`. |
| `cargo test -p preck-shell --test find_page` | Linux | The page test of find in the page and zoom on the engine (issue #365, [`design/ux/find-and-zoom.md`](design/ux/find-and-zoom.md), `preck/shell/tests/find_page.rs`). The test starts a small server on the loopback address with a page in which `needle` appears three times in text that is shown (and again in a paragraph that is not displayed, one that is hidden, a script and a template), and the engine with it. The bar (`find::bar::Bar`) is opened and the word typed: the page answers "1 of 3" and has the first match selected; the next match twice gives "2 of 3" (case ignored) and "3 of 3" with the page scrolled to it, one more goes round to "1 of 3", and the previous goes back to "3 of 3". A word that is not there, text that is only hidden, a word that a tag splits and a phrase over a line break are counted as the rules say, and closing the bar keeps the match selected. The page of the test also spies on every string built-in that a search could be handed (`charAt`, `toLowerCase`, `indexOf`, `RegExp.prototype.test`, `Array.prototype.join`, `JSON.stringify` and more) and records what each is given: words typed into the bar (some in the page, in other letters than the page's, some not) must never be in that record, and the record must hold the page's own text and a text that the test hands it itself, so that a spy that catches nothing cannot pass (rule FP9, which is the typed text never entering the page). Then the site is zoomed with the steps of the keys to 150%, the zoom is written to the profile folder and read again as a start reads it, the engine is given it (the page reports a device pixel ratio of 1.5), the word is found again at 150% with the same three matches, and a reset takes the host out of the file and gives the page 100%. What UI Automation reads of the bar, its count and the zoom indicator is checked on Windows by the step "Read the window through UI Automation" (`Read-Window 'find'`, [the Windows tree](checks/build/windows-tree.md)) against `preck/shell/uia-expected-find-tree.txt`, and by a unit test of `access.rs` against the same file (the AccessKit tree that the platform adapters publish). If the test fails, the line of its message says which step; the bar and the memory are `preck/shell/src/find/` and `preck/shell/src/zoom/`, the engine side `preck/shell/src/engine/find.rs` and `engine/zoom.rs`. |
| `cargo test -p preck-shell --test keep_awake` | Linux | What the window asks of a Linux desktop while a page holds a screen wake lock. More [on its page](checks/tests/preck-shell.md#cargo-test--p-preck-shell---test-keep_awake). |
| `cargo test -p preck-shell --test kept_page` | Linux | What websites keep from one run of the window to the next. More [on its page](checks/tests/preck-shell.md#cargo-test--p-preck-shell---test-kept_page). |
| `cargo test -p preck-shell --test less_motion_page` | Linux | The page test of what pages are told of less motion. More [below](#cargo-test--p-preck-shell---test-less_motion_page). |
| `cargo test -p preck-shell --test location_page` | Linux | The page test of the location on the engine (issue #372, test LT3 and the first eight steps of LT5 of [`design/location.md`](design/location.md), `preck/shell/tests/location_page.rs`, which is the run of `preck-shell --check-location`, `preck/shell/src/check_location.rs`). The test starts a small server on the loopback address with a page that asks for the position once and a page that watches, each writing what it was told into its title, and the engine with no window, with its own test position switched on so that its own source, if it were reached, would be seen (the figures -37.0675 and -12.3111). The test allows every request for the location itself, and sets the place on the engine as the window will set it from its setting. With no place the page is told that no position is available (error 2); with a town it is told the town's point and 10000 m; with typed coordinates the point and 100 m for three decimals, 788 m for two, 7872 m for one and 78716 m for none, a negative zero as 0, and in every case no height, direction or speed. A page that watches is told once when it starts and nothing when its tab goes behind and comes back; when the place changes while it is behind it is told nothing, and the new place when the tab is in front; when the place is removed it is told that no position is available; when it is chosen again it is told it; and while a page of the window is in front of it (`Engine::set_covered_of`, which is what Settings is) it is told nothing until that page is gone. A place changed while the window is minimised (`Engine::set_minimised`) tells it nothing until the window comes back (issue #990). The tables of sections 5.3 and 5.5 are also unit tests of the code that decides (`preck/shell/src/permission/location.rs`), without the engine. If it fails, the line of its message says which step; what answers the engine is `preck/shell/src/engine/location.rs`. |
| `cargo test -p preck-shell --test location_question_page` | Linux | The page test of the question for the location (issue #375, tests LT3 and LT4 of [`design/location.md`](design/location.md), `preck/shell/tests/location_question_page.rs`). The test starts a small server on the loopback address (and on `127.0.0.2`, which is another host) and a page that asks once for the position after a click and writes what it was told into its title, and does what the window does with the engine (`Held::step_in`, `Permissions`, `Engine::set_place`): with no place chosen the question's second line says so (rule LQ2), and after "Allow this time" the page is told that no position is available and the engine says that it told it so, which is what the label "No place chosen" stands on (LQ3); Settings is put in front of the page, a place is chosen and Settings is left, and "Allow this time" has lasted through it, the label is gone and the page, asking again after a click, is told the place with no second question; on another site the second line names the place (LQ1) and "Allow this time" gives the page the place; a place changed while a question is open changes the line, and a typed place is shown with its numbers named; the place is removed and the label stands again; a new document has no label. The engine's own source of positions is armed with a test position and no page is told it (LT2). It needs no display. |
| `cargo test -p preck-shell --test location_system_page` | Linux | The page test of the system's location service (issue #376, test LT6 of [`design/location.md`](design/location.md), `preck/shell/tests/location_system_page.rs`, which is the run of `preck-shell --check-system-location`, `preck/shell/src/check_system_location.rs`). The test does what the window does with the engine (`Held::step_in`, `Permissions`, `Engine::set_source`) with a stand-in for the system's service that answers what it is told to and counts how often it was asked, and a small server on the loopback address (and on `127.0.0.2`) with a page that asks after a click and a page that watches. With the usual value nothing is asked of the stand-in; choosing the system's service asks it nothing either, a site that was allowed under the place is asked again with the line of the system's service in its question, and nothing is asked of the stand-in until a site is allowed under the new source and asks; "Allow this time" then gives the page what the stand-in answers, and not the place that is also set; a refusal and a service that finds nothing give the page the answer that no position is available (error 2) and the window can tell which; an answer holds only for the source it was given under, is written into the profile with it, and holds again when the setting is changed back; a page that watches is told what the service says and nothing more after the setting is changed back; and, on Linux, an answer of the engine's own source, armed with its test position so that GeoClue is not asked, is told to the page through the window's delegate. If it fails, its message names the step. It needs no display. |
| `cargo test -p preck-shell --test minimised_page` | Linux | The page test of a minimised window (issue #990, `preck/shell/tests/minimised_page.rs`). The engine loads a page from a server on the loopback address. With the window said to be minimised (`Engine::set_minimised`) the page is told that it is hidden and keeps its size, another tab that comes to the front is hidden as well, also one that comes because the shown tab is closed, and when the window comes back the page is told that it is visible, with no `resize`. It needs no display. That the window says so is checked on Windows (`etc/ci/check-title-bar.ps1`). |
| `cargo test -p preck-shell --test notification_page` | Linux | The page test of notifications (issue #333, section 15.1 of [`design/ux/permission-prompts.md`](design/ux/permission-prompts.md), `preck/shell/tests/notification_page.rs`). The test starts a small server on the loopback address and a page that asks for notifications, makes one whether it was allowed or not, and writes into its title what it was told (`asked:granted`, `asked:denied` or `asked:default`, then `shown` or `error`), and does what the window does with the engine (`Held::step`, `Permissions`, the profile folder, `Notifications`). A page with no click first is refused, makes a notification, is told `error`, and the engine hands the window nothing. After a click and "Block" the same. After "Remove" and "Always allow" the page is told `shown`, and the engine hands the window one notification, with the origin of the page (`http://127.0.0.1:` and the port), the title, the text with its line break and the tag; the window's list shows it with the host named ("Notification from 127.0.0.1:…") and the text on one line, and closing it empties the list. After the window is started again from the same profile folder, the page makes one with no click and no question, and it arrives as before. It needs no display, and no network beyond the loopback address. |
| `cargo test -p preck-shell --test pace_page` | Linux | The page test of the picture clock in the engine (issue #1224, `preck/shell/tests/pace_page.rs`). The test says what the screen is (`Clock::set_screen`). With the screen's picture held back, a page's animation stands; three moves of the pointer and a press reach the page with the newest place before the press; a move that waits goes to the tab that is left before another comes to the front; a minimised window is given no picture and, its page hidden as the window does it, its animation stands, and both go on when it is shown. It needs no display. |
| `cargo test -p preck-shell --test permission_page` | Linux | The page test of permission questions. More [on its page](checks/tests/preck-shell.md#cargo-test--p-preck-shell---test-permission_page). |
| `cargo test -p preck-shell --test second_start` | Linux | A second start on a folder that is held (issue #1126, `preck/shell/tests/second_start.rs`): the test holds the folder, starts the built program with an address and with none, and finds the address handed over and the program ended with code 0, with no display. The lock, the hand-over and the folders that cannot be used are unit tests of `data_folder.rs`. |
| `cargo test -p preck-shell --test settings_search_field` | Linux | The search field and the switches of Settings (issue #548, `preck/shell/tests/settings_search_field.rs`). They are laid out as the window lays them out: a long text must stay in one line, inside the field, with its end in view; the mouse and a finger must press the field, and a switch and the rest of its row when they lift. It needs no display and no engine. |
| `cargo test -p preck-shell --test site_button_page` | Linux | The page test of the site button (issue #278, section 11.4 of [`design/ux/site-button.md`](design/ux/site-button.md), `preck/shell/tests/site_button_page.rs`). The test starts a small server on the loopback address and loads a page into the engine with the blocker and the site button's own code (`SiteState`, the same that the window uses): a page with a script from another host that the lists stop and a script of its own that they let go. The tracker never reaches the server, and the button's count and the panel's "Show" say how many were blocked. The panel's switch is then turned off, as the window does: the list of sites where blocking is off holds the site and so does the profile's file, the count is cleared, the page is loaded again, and this time the tracker reaches the server. The switch is turned on again: the site is out of the list and of the file, the page is loaded again, and the tracker does not reach the server. A last step (rule SW1) turns blocking off for `127.0.0.1` and loads a page of one site with a frame from another (`127.0.0.1` and `localhost` on the same server), each way round: with blocking off for the page's site the frame's tracker reaches the server, and in a page of `localhost` a frame from `127.0.0.1` still has its tracker stopped. It needs no display, and no network beyond the loopback address. |
| `cargo test -p preck-shell --test tabs_page` | Linux | The page test of the tabs on the engine (issue #344, [`design/ux/tabs.md`](design/ux/tabs.md), `preck/shell/tests/tabs_page.rs`). The test starts a small server on the loopback address with three pages (one of them with a tracker on it) and the engine with the first; two more pages are opened after it, each a page of its own with its own title. Switching shows each in turn (`select_tab`), what the site button counted for the tracker belongs to the second tab and not the first (`SiteState::swap_page`), the second tab is closed (the list of tabs and the engine agree, and the third page is where it was), and then opened again from what was kept of it, in its place, at its address. Then the shown tab is closed with another than its neighbour to come: the engine's count of changes of the neighbour, which showing a page raises, stays the same, so the neighbour was not shown, also not for a moment (rule GR9 of [`design/ux/tab-groups.md`](design/ux/tab-groups.md)). The addresses of the tabs are written for the next start, as the window writes them, and a start that reads the profile folder again finds all three, in the order of the row; with the setting off, the file is taken away. The engine starts once in a process, so the restart itself, with the engine, is the second run of `preck-shell --check-tabs`. It needs no display, and no network beyond the loopback address. |
| `cargo test -p preck-shell --test typing_page` | Linux | The page test of typing (issue #331, `preck/shell/tests/typing_page.rs`, [`design/ux/commands.md`](design/ux/commands.md) section 4). The test starts a small server on the loopback address and a page with a text field that writes into its title what the field holds, which keys went down on the page and how many came up, and presses keys with the same code as the window (`keys.rs`: which keys are the page's, and the engine's key made from Iced's). A click puts the keyboard in the field; `h e l l o` are typed and read back, then a Space, a capital (Shift+W), and Backspace. Every key of the table that has a key (F6, F5, Tab, Shift+Tab, Alt+Left, Alt+Right, Ctrl+L, Alt+D, Ctrl+R, Ctrl+,) is pressed and released, and the page's list of keys and its field are the same afterwards: none of them, and none of their releases, reached the page. A letter then still arrives. Enter and Escape reach the page; Escape does not while the address field is edited and Escape has work to do; Ctrl+Shift+L is not Ctrl+L and reaches it. Last, the page's count of key releases is the count of key presses that it was given, so a release is passed on only for a press that was. It needs no display, and no network beyond the loopback address. |
| `cargo test -p preck-shell --test zlib_names` | Linux | The window exports no name of zlib (issue #1251, `preck/shell/tests/zlib_names.rs`): `nm` reads the dynamic table of the built program. It needs no display. |
| `cargo test -p preck-shell --tests --no-fail-fast` | Linux and Windows | Every test of the browser window's crate, run with `PRECK_SHELL_TEST_MULTIPROCESS=1`: the page tests with the pages in content processes, and `crash_page` ([The window with pages in content processes](#the-window-with-pages-in-content-processes), issue #934). Windows runs it a second time, in the same step, with `PRECK_SHELL_TEST_SANDBOX=1` too: the content processes are under the lockdown (issue #945). This also runs on Windows the page tests whose own rows name Linux only: a failure of one of them can come from either system. |
| `cargo test -p preck-uia-check` | Windows | The comparison that the UI Automation step of the Windows job makes ([The Windows tree of the browser window](#the-windows-tree-of-the-browser-window), issue #120): the file of expected controls is read, a mistake in it names its line, and a control that lost its name or its type, one that is missing, one that is new and one that moved are each named, and so is a value that the file expects and the field does not hold (issue #118, `value="…"` in the file). It needs no window and no Windows, and runs on Windows only because the step it belongs to does; `cargo test -p preck-uia-check` passes on Linux too. |
| `cargo test -p script_tests --no-default-features --features boa,gc-stress` | Linux | The generated glue of the real interfaces runs. More [on its page](checks/tests/script_tests.md#cargo-test--p-script_tests---no-default-features---features-boagc-stress). |
| `cargo test -p servo-script-bindings --features generator-tests` | Linux | The tests of generated glue. More [on its page](checks/tests/servo-script-bindings.md#cargo-test--p-servo-script-bindings---features-generator-tests). |
| `cargo test -p servo-script-bindings --no-default-features --features boa,generator-tests` | Linux | The same test build and the same test with Boa. More [on its page](checks/tests/servo-script-bindings.md#cargo-test--p-servo-script-bindings---no-default-features---features-boagenerator-tests). |
| `cargo test -p servo-script-bindings --no-default-features --features boa,generator-tests,gc-stress` | Linux | The same, collecting at every allocation. More [below](#cargo-test--p-servo-script-bindings---no-default-features---features-boagenerator-testsgc-stress). |

#### `cargo test -p preck-broker`

- `tests/answers.rs`: a content process that never reads its answers does not stop a thread of the first process (F31, issue #511).
- `tests/answers_bounds.rs`: the bounds of what the first process holds and queues for a content process (F31 and F37, issue #511).
- `tests/arms.rs` takes checks 2, 3 and 6 one arm at a time: every message of web storage, IndexedDB, client storage, the Cache API and the network that carries an origin, names a bottle, or is only the first process's, is built and checked, so that an arm that is made to pass everything fails by its name.
- `tests/asks.rs` starts a real content process (`preck-broker-test-child`) with the channels that the engine gives one, and has it ask for the cookies, the storage, the `file:` resources and the clipboard and permissions that it has no right to (also in another site's name), as well as for its own;
  the test requires what the process was answered, what reached the network and the storage threads, and the refusals that the record kept with the line that each would log (that the line is written to standard error is the smoke test's to show).
- `tests/canvas.rs` (check 33, F6 of #400) holds every command of the canvas thread's channel to its rule, through the real gate and the real answer (the constellation's reply passes through the first process, and the process is given its gate and its canvas's number), with a stand-in for the canvas thread that counts what the real one would panic at (a number that is not live): a canvas that another process made or that was never made is refused, a canvas that was destroyed is not named again (in a batch either), a batch is checked command by command and may not hold a batch, an image key is one that the first process gave that process (the answer to its request, or a batch that the constellation sent to its page;
  two processes of one window do not share them), a canvas is bounded in size and in number and in all its pixels, the first process waits for at most 32 answers, and the canvases of a process that ends (or that are made after it ended) are destroyed.
- `tests/descriptor_budget.rs` (check 55, issue #532, Linux): the one budget of descriptors of all content processes, the bounds of prefetches and WebSockets, and that a closed process's requests are cancelled.
- `tests/display_list.rs`: a display list whose data is announced and not sent does not make the window's thread wait (issue #645).
  A display list keeps only the text of the font instances that its process was given, of web fonts and of system fonts (the latter Linux only), and the process is counted once for the list (issue #1238; `components/servo/tests/multiprocess/text_of_its_own.rs` requires that honest pages lose no text). A list that names an image whose key the process was not given is refused (issue #1421; `components/servo/tests/multiprocess/images_of_its_own.rs` requires that honest pages lose no picture).
- `src/display_list/tests.rs` (check 18, issue #1014) holds a display list to each rule of [what a whole list is](design/process-broker/1014-whole-display-lists.md), and draws with a real WebRender what the gate lets through at its limits.
- `tests/embedder.rs` (issue #398) builds every `EmbedderMsg` that the engine sends (31, and the two of the gamepad with its feature) and checks it: a test for each of checks 26 to 29 (the window that a message is for, what only the first process sends, writing to the clipboard, a position and a notification after an "allow";
  since the second review also, for check 26, that the title, icon and load status of a window are set only from the window's page or one that is loading, that the accessibility tree is the active page's own with an epoch that the constellation set, and that a closed page is named for ten seconds and no longer, and, for check 29, that a notification names an origin of the process), for check 5 (a read for the person needs a paste, a read for a page needs its own unused click within two seconds) and for the page, the `is_frame` flag and the number of open questions of check 11, one that every message is in one class of the three that the tests know, and one that section 5.6 of the design note has a row for each message.
- `tests/external_images.rs` (issue #909, Linux and Windows, IPC off) has the thread that paints ask the real thread of the GL players for the frame of a player that is gone, of one that has no frame and of any player once that thread has ended, and requires each time that it is answered and that the frame is left out.
- `tests/font_descriptors.rs` (Linux and Windows) turns IPC on and samples the peak of `/proc/self/fd`, or on Windows of the program's handles, while 3,000 requests (20,000 on Windows) go through the font gate, once with refusals whose way back the process never reads and once with a service that does not read its port;
  the peak stays within the bound that the test works out (three for each sender that is answered into, 256 in the test, and 16;
  on Windows also the handles of what still waits in the channel), and when the process or the service reads again the requests that follow are answered and passed on.
- `tests/fonts.rs` (check 32, F5 of #400, Linux only: a system font is named by a path there) holds every message of the font service to its rule, through the real gate with a stand-in for the service: what only the first process sends is dropped, the keys and instances of a window that the process holds no page of are answered with dummies, and the number of keys and different instances a process may be given is bounded.
  What the service itself refuses (a system font that it never named is neither read nor loaded, and a web font's instance no longer panics its thread) is tested against the real service in `components/fonts/tests/system_font_service.rs`, which `./mach test-unit` runs.
- `tests/gl_context.rs` (check 35, issue #840, Linux and Windows, IPC on) sends the GL context of a window through a channel between processes, inside its own process, and requires that it arrives with no context, no display and no channel to the GL player thread.
- `tests/gpu_descriptors.rs` (Linux and Windows) turns IPC on and samples the same peak as `tests/font_descriptors.rs` while 3,000 messages (20,000 on Windows) that each carry a sender go through `GenericReceiver::route_bounded` (which the canvas thread and the WebGL thread read with), through the canvas gate and the WebGL gate with a thread that does not read, and through the WebGL gate while it answers refusals into a sender that the process never reads;
  the peak stays within the same bound, with 24 in place of 16.
- `tests/identifiers.rs`: identifiers, file tokens and blobs: what a content process may name (checks 19 to 25, issue #397).
- `tests/images.rs` (check 18, issue #953, Linux and Windows) holds what a process says about its images to the images that it has: only an image that it added is changed or deleted, in its own window, painting waits only for images that the process has in that window, a message about one that was just deleted is left out and not counted, and two processes of one window do not touch each other's;
  `tests/canvas.rs` and `tests/webgl.rs` require that a key of a canvas or a context is used for nothing else.
- `tests/large_answers.rs`: on Windows, a write that fails while the process is still there ends its stream (F31 and F44, issue #510).
- `tests/late.rs`: messages that are read after the constellation has collected the process (issue #780).
- `tests/lifeline.rs` (issue #771, Linux and Windows) starts real content processes and watches their lifelines (on Linux it also counts their threads, issue #1236: a process with more than its limit is ended, by the watch of its lifeline and by the wait that a media process has, and one with many threads within the limit is left): one that only stays silent is left alone (on Windows it is tried up to three times when the one refusal is that of two silences, a stop-gap of issue #771); one that sends into its lifeline, one that closes it and runs on, and one that sends half of a large message (at once, or after the watching has waited a while) are ended, and the half message holds up no message of another process; a reading that fails is a refusal; and the process's number is still held while what is kept under it is let go. Issue #844: a process that was told to end and runs on is ended after the written time and not before, one that is about to end is left to, one with 1,000 refusals is ended and one with 999 is not, and the first process gets its threads, descriptors and handles back.
- `tests/media_process.rs` (check 19, issue #460) holds what a content process may ask about its media process: one at a time, a new one only after the last has ended, at most six starts in a minute, a report only while it has one, and the event loop and number are those that the first process wrote.
- `tests/memory_profiler.rs`: check 31 against the real memory profiler, which a dead or silent reporter must not stop.
- `tests/namespace_descriptors.rs`: check 31 and the first process's descriptors (issue #400).
- `tests/first_process_says.rs` (checks 45, 46 and 52, issue #1035): what a load and a navigation of a content process may hold, the page's address and the person's act as the first process writes them into a request.
- `tests/no_descriptors.rs` (check 55, issue #532, Linux): with the limit on descriptors lowered, a message whose descriptors cannot be taken is refused whole, and what the first process makes for a message is refused and not a panic.
- `tests/pages.rs`: what a content process may say to the constellation and to painting (checks 13 to 17, issue #396). Issue #844: a page that is being closed makes no new page.
- `tests/paint_memory.rs` (check 55, issue #532): no shared memory of a message for painting is held while the message waits.
- `tests/profilers.rs`: checks 30 and 31: the profilers, the hang monitor, the namespace request and the threads of the client-storage gate (issue #400).
- `tests/request_preflights.rs` (check 47, issue #1035): a method or a header that needs a preflight is refused where the network would make none, and what a page's `EventSource` and `report-uri` reports send goes on.
- `tests/request_marks.rs` (check 43, issue #877) sends a request in every way there is with each value that only the first process or the network writes: the mark of the window's own download and the two other marks, a tainting, each header that no script may write, and each method that no script may use, also when a header asks for it.
- `tests/request_tabs.rs` (check 42, issue #717) sends a request in every way there is, for a tab that the process holds, for one that it never held and for none: from a page, a frame of another site, a shared worker whose first page is gone, a service worker's manager, a page that was just closed and one that stays in the session history, whose navigations go on for no tab.
- `tests/router_thread.rs`: the router that reads the answers of one content process ends with the process (F31, issue #511).
- `tests/rules.rs` has a test for each of the broker's checks (check 11 is the document that asks for the clipboard or for a permission: a page of another site, or text that is not an origin as the web writes it, is refused and the read or request is answered;
  check 1 has two: the second shows that a content process cannot read or set an `HttpOnly` cookie of a site that it holds;
  check 6 has two: the second shows that it cannot delete a cookie, `HttpOnly` or not, of a site that it holds): a process that holds one site is refused what belongs to another and is allowed what is its own;
  one more test shows that a worker manager's process (`admit_worker`) is refused another site's cookies and storage through its own channels.
- `tests/send_queue.rs`: what the first process sends to a content process does not stop the thread that sends (F31, issue #511).
- `tests/shared_blocks.rs`: a shared memory block that is shrunk after it was sent is refused, and the first process lives (F44, issue #687).
- `tests/shown.rs` (check 44, issue #802) sends every message that shows something in a tab or asks the person something there, on every channel, for a page that is shown, one that was just left, one in the session history, one that the person went back to, and frames;
  one more test leaves the page and shows it again on another thread while it asks 100,000 questions and reads the clipboard as often, and requires that no question stays open and no read is passed on.
- `tests/webgl.rs` (check 34) does for the WebGL thread what `tests/canvas.rs` does for the canvas thread (contexts, `Exit`, `ClearPainterResources` and `FinishedRenderingToContext` refused, an image key that another process of the window was given, `PixelStorei` of a name that is not a pack name, an upload whose data is shorter than what it names, a command that says too little about the memory that the driver reads or writes (issue #910), the window of a context, a swap that lists a context that the process does not hold, the answer's sender that is the gate and not the thread's, sizes and numbers, the WebXR commands, which are the first process's own, what is removed when the process ends).
- `tests/webgl_data.rs` (check 36, issue #779, Linux and Windows, IPC on) has one process send 20 `BufferData` and `BufferSubData` commands whose data it keeps back, and requires that each is refused and that every answer of the WebGL thread to a second process comes within a second.
- `tests/webgl_waits.rs` (check 34, issue #858, Linux and Windows, IPC on) has one process ask for a WebXR layer manager, and wait for a fence for longer than it may, and requires that each is refused and that every answer of the WebGL thread to a second process comes within a second.
- `tests/webxr.rs` (check 38, F41 of #400) holds the five requests of a page's WebXR registry to the rule, through the real gate and the registry's own calls (`supports_session`, `request_session`, `set_device_change_callback`...), with a stand-in for the main thread's registry that notes what it was sent before it answers: the requests for a session and for support are counted together for a minute, a session is only for a window that the process holds a page of, the lists of features are bounded, a mock device needs the test API and is bounded, a callback is only for a page that the process holds, once, and bounded, the removal of a callback is only for such a page, a refusal is answered as no device, an immersive session needs an act of the person on a page of its window (not a command of the window, not an act on another window, and not an old act, and not an act on a page that was left since), the sessions of a process are counted, and the callbacks of a process that ends are removed;
  the stand-in reads only when it is woken, and counts a wake that finds its channel empty (the wake must come after the request is in the channel).
- `tests/webxr_main_thread.rs` (check 38, Linux only: IPC on) runs the real `MainThreadRegistry` on a thread that makes a frame every 5 milliseconds, with a device of its own that grants inline sessions as `Paint`'s fallback does and counts the ones that are alive: a process that never reads the reply to its request, or its callback for `devicechange`, with the socket full, does not stop the frames (more than 20 in a second) or another process's answers;
  at most 4 sessions are granted, the fifth is answered as no device, a session that the process ends itself leaves room for another, the sessions end when the process ends, and one that was being made when the process ended is ended when it is made;
  and the thread of the gate that tells a process's callbacks ends with the process.
- `tests/workers.rs`: what the first process lets a worker's manager say to the constellation (check 37, issue #400). Issue #844: what a manager says for a page that has gone does not count towards the end of its process.

#### `cargo test -p preck-process`

One item for each test file: [Tests of `preck-process`](checks/tests/preck-process.md).

#### `cargo test -p preck-shell --test less_motion_page`

The page test of the setting that asks websites for less motion (issue #852, `preck/shell/tests/less_motion_page.rs`).
The engine loads a page with a frame of the same site and a frame of another, from a server on the loopback address, with the setting on from the start.
All three must answer `reduce` through `matchMedia` and through a style sheet, `no-preference` once the setting is turned off and `reduce` once it is on again, each time without being loaded again and with a `change` event; a new tab must be told what the setting says.
While the system asks for less motion, a smooth scroll of a script must be at its place at once, and must not be once the system asks for nothing (issue #1222).
It needs no display.
If it fails, the message says which step and what the page and its frames said; the code is `Engine::set_less_motion`, `components/servo/servo.rs` (the observer of the preferences), `components/script/event_loop/script_thread.rs` (a change of the preferences) and `components/layout/layout_impl.rs`.

#### `cargo test -p servo-script-bindings --no-default-features --features boa,generator-tests,gc-stress`

The same, in the mode that collects at every allocation (the feature `gc-stress` of `preck-js`, [`design/boa-swap/gc-stress.md`](design/boa-swap/gc-stress.md)): the test's thread starts with a threshold of 0 and the growth rule off.
Every test of generated glue ends with the thread's orderly shutdown and the count of live DOM objects (`js::dom::testing::on_a_thread_of_its_own`);
a count above zero fails the test.

#### Web platform tests on Boa

Since issue #627 (decision D7 of [milestone 5](design/boa-swap/milestone-5.md)) the Linux part `servoshell on Boa` runs `console/`, `html/webappapis/timers/`, `dom/events/` and `dom/nodes/` through WebDriver on the `servoshell` that it has just built, with 4 processes, and compares what it gets with [`tests/boa/wpt/failures.txt`](../tests/boa/wpt/failures.txt). Each line of that file names a test, or a subtest of one, that does not pass on Boa. The step fails on a failure that is not listed, on a crash where no crash is listed, on a listed line that passes or is no longer reported, and on a run that did not end. What a change mends is therefore taken out of the list by the same pull request. `tests/wpt/meta` describes SpiderMonkey and is not asked what to expect; the runner still reads it for the preferences of each directory and for the tests that are switched off.

A test that ends in `CRASH` or `TIMEOUT` has one line, for itself: how many of its subtests it reported before it ended is chance, so they are not compared. A line that begins with `FLAKY` passes with either result (for a test, with all its subtests); those are what did not agree between runs of one build. A debug build on a shared runner is not steady, so when at most 40 tests differ from the list they are run once more: a difference that does not come back is printed as a warning on the run's page and does not fail the step. A crash that comes only now and then passes this way too: read the warnings.

**Run it yourself**, on Linux: `./mach build --features boa`, then `python3 etc/ci/boa_wpt.py run`. To write the list again, give `python3 etc/ci/boa_wpt.py update` the raw logs (`./mach test-wpt --log-raw`) of complete runs of all four directories, or the files of the artefact `boa-wpt-logs` that every run of the part keeps for 7 days; it keeps the `FLAKY` lines that the list has and marks as `FLAKY` what the logs do not agree on. `python3 etc/ci/boa_wpt.py --self-test` tries the comparison, and the step runs it first.

**Minutes.** On the hosted runner the four directories (749 tests) took 442, 445 and 514 seconds in three runs of one debug build, so 7 to 9 minutes on top of the build; no result differed between the three. In the first run of the part with the step, the tests took 460 seconds and the whole part 16 minutes, under the limit of 30, so `dom/nodes/` stays in every run.

## The window with pages in content processes

Since issue #934 `preck-shell --multiprocess` runs its pages in content processes ([building.md](building.md#running-pages-in-content-processes)). Both build workflows run `--check`, `--check-tabs`, `--check-tabs-again` and `--check-downloads` once more with the option (on Linux after the same checks without it, on Windows in the window part), then `--check` once more with `--sandbox` too (issue #945; on Linux the step also requires the line with which a locked-down content process says so), and all the page tests of the window with `cargo test -p preck-shell --tests` and `PRECK_SHELL_TEST_MULTIPROCESS=1`, which has the engine of each test start `preck-shell` as its content processes (`preck/shell/tests/support/processes.rs`). One of them, `preck/shell/tests/crash_page.rs`, is always run that way: it ends the process of one of two tabs from outside and checks that the window is told, that the tab shows the page for a crashed tab, that the other tab goes on, and that "reload" brings the page back with its scripts (issue #1030); it then ends the processes again and checks that asking for another address leaves the crash too, and last that the process of an empty page (`about:blank`), which is not fetched, also leaves the page for a crashed tab. Last (issue #1155) it asks right after the crash, before the page for a crashed tab is there: 50 times for another address, and then for Reload, Back and Forward, and checks that each does what it says and that the lost page is still in the history. The same with every page in the program's own process, where a panic ends the page's thread, is `test_a_request_right_after_a_crash_is_not_lost` in `components/servo/tests/crash.rs`, which `./mach test-unit` runs. A second test in the same file starts `preck-shell --check-location --multiprocess` and checks that a content process is started. It is no check of its own; it is part of the two build workflows.

## What runs on every pull request, and what does not

**On every pull request** that changes more than documents ([Documents only](#documents-only)) and is not a draft ([Drafts](#drafts)) (and every push to `dev` or `main`), in the checks above:

| What | Where | Why it is on every pull request |
| --- | --- | --- |
| Debug build of servoshell, with `crown`, `--locked` and warnings as errors | Linux and Windows | A change that does not compile, or that adds a warning, or changes `Cargo.lock` without saying so, is the commonest breakage and must never reach `dev`. Windows is the first target, so it is not left to a later job. |
| Servo's smoke test (`./mach smoketest`) | Linux and Windows | It shows that the program that was built starts and exits. About 2 to 5 seconds. |
| Headless smoke test (`preck-headless smoke`, then again with `--single-process`; on Linux also with `--sandbox`) | Linux and Windows | [Below](#headless-smoke-test-why-on-every-pull-request). |
| Media probe (`etc/ci/check-media-probe.ps1`: `preck-headless load docs/media-probe/media-probe.html`, compared with the expected file) | Windows | The programs were built without GStreamer: `canPlayType` answers `""` for sixteen types and the other interfaces are as they were (issue #269). It runs again on the collected copy of the download. Seconds. |
| The browser window's tree read through UI Automation (`preck-shell.exe` started, then `uia-dump check-tree preck/shell/uia-expected-tree.txt`, and, since issue #117, `uia-dump expect-focused` after each move of the keyboard, and, since issue #118, `set-value`, `select-text`, `expect-value`, `expect-caret` and `expect-selection` on the address field) | Windows | A control that loses its name or its type, a tree that names the wrong control as having the keyboard, or an address field whose text, caret or selection a screen reader cannot read or change, makes a screen reader's view of the window unusable and changes nothing that can be seen, so no other check would notice. The check reads the window through the interface a screen reader uses, since nobody can listen to one here. 21 seconds, and 2 more for its tests (run 48690976561); the keyboard questions added no more than a second (run 48710545800; see [the time it adds](#the-windows-tree-of-the-browser-window)). |
| Unit tests (`./mach test-unit`, 1,117 tests in 66 programs, and the `cargo test` commands of the table [Tests of each crate](#tests-of-each-crate) that are not about the JavaScript engine) | Linux and Windows | They are the project's own safety net. After the build they cost 5 to 11 minutes, which is the price of compiling the tests; running them takes under a minute. |
| JavaScript engine tests (`preck-js-check` and `preck-dom-check`, once with SpiderMonkey and once with Boa) | Linux | They are the test of the plan's central claim, that code written against SpiderMonkey's names means the same on Boa. Seconds to run; the cost is compiling Boa, Wasmtime and the tests. The test that must not compile (`preck/dom-check/tests/compile_fail.rs`) asks Cargo where the built crates are with the packages and features of these two commands, so that it builds nothing; with other arguments the SpiderMonkey build of `mozjs`'s glue ran again inside the test, which took 620 s instead of under a second (run 48729775625). With the same arguments as the step the SpiderMonkey `compile_fail` takes 11.6 s in CI (five runs of `rustc` against the engine's crates), and the step 617 s against 557 s before issue #142, the difference being the compiling of `preck-dom-check` and its tests (run 48762223484).
| Script tests (`./mach test-scripts`) | Linux | They test `mach`'s Python code, which is the same on both systems. |
| Clippy, warnings as errors, also over our crates' tests | Linux | Rust's lints catch mistakes the compiler does not, at a cost of about 8 minutes. The crates under `preck/` are linted a second time, with their tests, for about 3 minutes more. |
| servoshell on Boa (`cargo check --locked -p servoshell --no-default-features --features boa,default_engine,media-gstreamer`, in the Clippy job) | Linux | The Boa build of `servoshell` is type-checked and borrow-checked, with every web feature of a real build: a change on SpiderMonkey that breaks a file on Boa fails the pull request that makes it. It replaced, with issue 14 of milestone 4, the ratchet of the lists of files that did not build yet ([Clippy](#clippy)). The cost of the step is in the pull request of issue #443. |
| `./mach build --features boa --locked` (the part `servoshell on Boa` of the Linux workflow) | Linux | [Below](#the-boa-build-why-on-every-pull-request). |

#### The Boa build: why on every pull request

The Boa build of `servoshell` is made, debug, from nothing, on a runner of its own (since issue #477;
before, the one job deleted the output of the SpiderMonkey build first, because the runner's disk has no room for two builds).
Its compiles (about 1,500) are kept in the part's [own store](#the-parts-own-stores-issue-592).
Since issue 15 of milestone 4 ([#444](https://github.com/Preckster/project-sisu/issues/444)) it also runs the program it made, on the build-check page of `docs/building.md` (`docs/design/boa-swap/pictures/build-check.html`;
`check-page.sh` in the same folder), twice: `servoshell --headless --exit --output` in one process, and `servoshell --multiprocess --sandbox --headless --exit --output`, where the page loads in a content process under the test lockdown with new machine code banned (a Boa build has no `js_jit`, which would lift the ban).
Since [#614](https://github.com/Preckster/project-sisu/issues/614) the page's script runs, and a page of classic scripts (`build-check-scripts.html`: inline and external scripts, errors with their file and line, `setTimeout` with a string, and since [#629](https://github.com/preck-dev/project-sisu/issues/629) the column and the error of an `ErrorEvent`, muted errors and rejections, `unhandledrejection` and `rejectionhandled`) is loaded the same two ways.
Each of these PNGs must be the same bytes as that of the page which shows the expected text without a script (`build-check-expected.html`, `build-check-scripts-expected.html`).
Since [#631](https://github.com/Preckster/project-sisu/issues/631) the same is done with `build-check-stubs.html`, which tries every stub that script can reach and must show `build-check-stubs-expected.html`;
it needs an origin, so `check-page.sh` serves it on 127.0.0.1 with `python3 -m http.server`.
Every run of `check-page.sh` has a storage of its own (`--temporary-storage`, since [#1288](https://github.com/preck-dev/project-sisu/issues/1288)): the port can be one that an earlier run had, and with a storage that stays, the database of `build-check-stubs.html` would be there already, no `upgradeneeded` would come and the run would not end.
A run fails if servoshell does not end with status 0 within 120 seconds, if it logs a panic (a stub of the Boa build that is reached panics, decision D3 of the milestone), if it writes no PNG, and the second also fails if no content process logged `preck-lockdown: content process N: ... new machine code is banned` on a line marked `[content N]` with the same number (since [#936](https://github.com/preck-dev/project-sisu/issues/936)), so a content process that did not start, or did not get the lockdown or the ban, fails it.
Both PNGs of the build-check page must also be the same bytes as the one that the SpiderMonkey build made in the step "The build-check pages, rendered on SpiderMonkey (check-page.sh)" of the build part, which also renders the page of classic scripts and its expected page and compares the two (and since [#630](https://github.com/Preckster/project-sisu/issues/630) the pages of `eval` under a content security policy and under Trusted Types, `build-check-eval.html` and `build-check-trusted-eval.html`, which the Boa part loads in both ways too);
the comparison between the builds is a step of whichever of the two parts is later.
Since issue [#540](https://github.com/Preckster/project-sisu/issues/540) it does the same with a second page, `build-check-slots.html` (a `<details>` with content and a shadow tree with a slotted node, which layout reads through the slot), in both ways, and compares with the PNG that SpiderMonkey made of that page.
A check of the part `servoshell on Boa` that fails does not end its step (issue #1169): the pages after it are loaded too, and the step fails at its end with a list of what failed.
When two pictures differ, `check-page.sh` prints the log of `servoshell` of each, and the pictures and logs are uploaded as the artefact `differing-pictures-boa`, kept for 7 days.
The runs add a few seconds to the job (the step prints how many);
the SpiderMonkey renders add a few more.
What the build costs is in the pull request of issue #443.
Since [#633](https://github.com/Preckster/project-sisu/issues/633) Windows has a part of this name too ([Windows build and test](#windows-build-and-test), point 6).

#### Headless smoke test: why on every pull request

It shows that pages load, run scripts, lay out and render, that failures are reported, and that runs are isolated;
the first run does so with page content in content processes (the default), the second with every page in the servoshell process.
On Linux a third run has the test lockdown on, and shows that pages still render when a content process may not open files (fonts, issue #93), and that none is refused a file, a program or a socket (issue #94), and that every content process logged that it was locked down (the check for refusals alone is green when none was).
With content processes it also shows that the first process does what issue #95 asks of it ([`design/process-broker.md`](design/process-broker.md)): a page that asks for a `file:` address is refused, the refusal is logged and the page goes on;
a shared worker that asks for one is refused under the name of its manager process, and goes on;
a page that a redirect leads to another site has its cookies and storage;
and no other page was refused anything.
Seconds each.

**Not run on pull requests, and not run anywhere yet.** Each of these needs a decision that is not this job's to make: the rules for the workflows of the checks allow no schedule, no manual run and no other trigger, so "less often" can only mean "on a push to `dev` or `main`", and nothing needs that yet.

| What | Measured cost | Why it is left out |
| --- | --- | --- |
| A release build (`--release`) and its smoke test | Linux: build 14 min 49 s. Windows: build 23 min 44 s. Both passed the smoke test. Measured once each, on this pull request, without the unit tests. | The debug build already compiles the same code and runs the same tests. A release build finds only what differs between the profiles (optimisation-dependent bugs, build-time errors in release-only code), and it would roughly double the wait on Windows. **Proposal:** a job that runs on a push to `main` only, so on each release, which is when it matters; it can be copied from the two jobs above with `--release`, and it needs its own pull request. |
| Web Platform Tests (`./mach test-wpt`), all of them on the build with SpiderMonkey | Not measured. Servo runs them in 20 chunks on its own runners, after a build. | Hours of runner time, a release build, and a test image that Servo builds and stores. Our engine is still Servo's, whose results Servo publishes. Worth doing when our changes affect behaviour. Four directories run on the Boa build ([Web platform tests on Boa](#web-platform-tests-on-boa)). |
| Servo's other test commands: `test-devtools`, the C API tests (`servo-capi-tests`), the build of `libservo` with the oldest supported Rust version | Not measured. | Nothing of ours uses them yet. Each can be added as a step when something does. |
| Other platforms: macOS, Linux on ARM, Android, OpenHarmony | Not measured. | Not target platforms yet (the roadmap puts Windows first). |
| Code coverage, benchmarks, and uploads of packages or timings | Not run. | Servo's versions need secrets (the coverage and benchmark services) or artefacts, which the rules forbid. The one artefact we make is the Windows test build, which needs no secret ([The Windows download](#the-windows-download)). |
| `./mach package` | Not run. | It builds the installer and is needed for releases only. On Windows it needs WiX, which the runner does not have. |

## The servers that a check starts

A check does not guess how long a server of its own takes to start: it waits until it answers. How, and which steps: [The servers that a check starts](checks/servers.md).

## What every workflow has in common

These follow the rules in the ticket for #4.
They are the rules of the six workflows of the checks.
`windows-start-loop.yml` (issue #701) keeps them too, but is started by hand only (below), and so is `job.yml` (issue #758, [Jobs by hand](#jobs-by-hand)).
Two workflows have other triggers and a wider permission, and give their own rules: `release-build.yml` (issue #234, [Releases](#releases)) and `codeql.yml` (issue #681, [Code scanning](checks/code-scanning.md#code-scanning)).
Neither uses a third-party action.

- **Triggers.** `pull_request` with `branches: [main, dev]` (the two build workflows also name the types `opened`, `synchronize`, `reopened`, `ready_for_review` and `labeled`, [Drafts](#drafts)), and `push` with `branches: [main, dev]`. Nothing else: no `pull_request_target`, `workflow_run`, `issue_comment`, schedule or manual trigger. A pull request that targets another branch starts nothing, and neither does a push to another branch.
- **Permissions.** `permissions: contents: read` at the top of each file. The one thing wider in these workflows is `actions: write` for the two jobs that delete older stores after a push to `dev` ([The build cache](#the-build-cache)); `job.yml`, which is no check, also gives its job `Plan` `actions: read` ([Jobs by hand](#jobs-by-hand)). The repository's default token is read-only as well (`gh api repos/preck-dev/project-sisu/actions/permissions/workflow` says `"default_workflow_permissions":"read"`).
- **No secrets.** The workflows use none, and the repository has none. `actions/checkout` is told not to keep the token (`persist-credentials: false`).
- **Stores and artefacts.** The two build workflows keep their compiled crates between runs, in one store for each part ([The build cache](#the-build-cache));
  `job.yml` reads the store of the unit tests and uploads none, no other job uses a store, and neither does the release build.
  Only a push to `dev` uploads a store that a run will take, so a pull request cannot leave anything behind for `dev`, `main` or a release to pick up.
  Uploaded: the Windows test build of issue #122, and only for a push to `dev` and when every part passed ([The Windows download](#the-windows-download);
  before it is offered, the build part keeps the same folder for one day as `windows-programs-staged`);
  the pictures of the window's checks and of the Boa build on Windows (14 days);
  and, on every run of `Linux build and test`, the build-check pictures of the SpiderMonkey and the Boa build (`build-check-spidermonkey` and `build-check-boa`, one day each), which the later of the two parts downloads and compares;
  when pictures differ on the Boa build on Linux, those pictures with the logs of `servoshell` (`differing-pictures-boa`, 7 days);
  and, only for a push to `dev`, each [part's store](#the-parts-own-stores-issue-592) (14 days), which that part downloads in later runs: the one kind of artefact that a run takes from another run.
  The job `Windows download` downloads `windows-programs-staged`.
  No other job downloads an artefact.
  (`job.yml` keeps the log and results of each of its parts for 7 days.)
- **Actions.** Only GitHub's own, each pinned to a full commit: `actions/checkout`, `3d3c42e5aac5ba805825da76410c181273ba90b1`, which is `v7.0.1`; `actions/upload-artifact`, `cf430e030ddbb5b0abf93d22962f4752f3646cd9`, which is `v7.0.2` (both build workflows and `job.yml`); and `actions/download-artifact`, `9000827ccba6bdab643e8b6fd33ac0654aef8333`, which is `v8.0.2` (two Linux parts and the job `Windows download`). There is no third-party action. Everything else is a plain shell step, among them the download of `sccache`, which is a program and not an action ([The build cache](#the-build-cache), "Why it is trusted").
- **Concurrency.** Each workflow has its own group per pull request (`style-<number>`, and so on).
  A new push to a pull request cancels the run it makes out of date, which saves runner time on a pull request that is pushed to often.
  **No job may have `always()` in its `if:`** (issue #592): such a job runs in a cancelled run too, so it waits for a runner although its result is of no use.
  On 23 December 2026 the closing jobs of superseded runs stood in a queue of over 100 jobs, and 8 such runs were cancelled by hand.
  A job that has to run after a failed one has `if: ${{ !cancelled() }}`.
  The step `python3 etc/ci/builds_needed.py check` of `Style` fails for a job with `always()`.
  **Seen on `dev`** (24 December 2026, UTC): merges at 18:14:05, 18:17:24 and 18:19:25 and one more at 18:23:06. In each of `Clippy`, Linux and Windows the run of 18:11:15 went on, the runs of the first three merges were cancelled while they waited, and the newest one waited (Linux runs 51641237155 and 51643098650).
  A push to `main` is never cancelled and never replaced, and neither is a push to `dev` of `Sign-off`, `Style` or `Dependencies`: the group of such a run is its own number (`style-<run id>`).
  **For pushes to `dev`, `Clippy`, `Linux build and test` and `Windows build and test` have one group each** (`clippy-dev`, and so on;
  issue #592): the run in progress finishes (`cancel-in-progress` is off for pushes), one newer run waits, and when a still newer push arrives GitHub cancels the one that was waiting.
  So merges in quick succession leave at most one running and one waiting run of each workflow, and pull requests do not wait behind a queue of old commits.
  - **A cancelled run of a push to `dev` means that a newer commit took its place**, not that something failed. The commit got no build of its own on `dev`; its pull request had passed the required checks before the merge, and the newer commit contains it. When a later run fails, the fault can come from any commit since the last run that was built, the dropped ones included.
  - **The badges** in the README show a cancelled run as `failing`, so they can be red from the moment a run is dropped until a newer run has finished. Then they show that run. To see whether something really failed, open the runs.
  - **Nothing needs a run for every commit.** The release build starts from a release and its tag, the release pull request has its own checks, and the [Windows download](#the-windows-download) is taken from the newest run that passed. A dropped commit has no download and uploads no store; the next run that is built does.
  - **Do not re-run an old run of `dev` while a newer one waits:** the re-run joins the same group and takes the waiting run's place.

  Until issue #592 every push had a group of its own, so that no badge turned red (issue #162), and on 22 December 2026 nine Linux and Windows runs of `dev` waited or ran at once while pull requests waited behind them.
  A push or a pull request starts 5 short jobs (`Style`, `Dependencies`, `Sign-off`, and the first job of the Linux and of the Windows workflow) and then 10 that build (`Clippy`, five Linux parts and four Windows parts): 15.
  About 60 jobs ran at once around noon that day (107 in the evening, [Jobs by hand](#jobs-by-hand)), so at least three runs go on at the same time before jobs wait for a runner.
  If bursts grow, merge fewer pull requests at a time (GitHub documents the rule that a waiting run is replaced in its page on `concurrency`).
- **Downloads that break off.** Every workflow that runs Cargo sets `CARGO_NET_RETRY` to 10, so that Cargo tries a request that broke off ten times more (its default is 3). A git source can break off with an error that Cargo does not try again: a `Clippy` run failed with "failed to get `boa_engine`", an SSL error. So `Style`, `Dependencies`, `Clippy` and the Linux parts fetch the crates in a step of their own, `python3 etc/ci/cargo_fetch.py`, which runs `cargo fetch --locked` and, if that fails, once more after 15 seconds (`--self-test` tries this; `Dependencies` runs it). `Clippy` and the Linux parts fetch for Linux only (`--target`).
- **Retries of downloads on Windows.** `Windows build and test` tries `.\mach fetch` (which runs `cargo fetch`) and `.\mach bootstrap-gstreamer` up to four times, waiting 15, 30 and 45 seconds between the tries, and prints a warning that names the command and the try each time it has to try again. It was added after run 48581087451, in which a download of the GStreamer package from Servo's `servo-build-deps` release failed with HTTP 502 ("Bad Gateway") and `Windows build and test` failed for it, on a push to `dev`, with no change of ours. The downloads of `uv` and `cargo-nextest` have the same retry (`Invoke-WebRequest -MaximumRetryCount 4 -RetryIntervalSec 15`). A command that fails four times still fails the job, so a real fault is only delayed by about a minute and a half. A retry that has to be used is shown in the log of the step as `::warning::mach bootstrap-gstreamer failed with exit code 1 (attempt 1 of 4). Trying again in 15 seconds.` The other downloads of the Linux jobs have no retry.
- **Pinned tools.** `uv` 0.11.16 (Servo's pin), `taplo` 0.10.0 and `cargo-deny` 0.20.2 (the version in `python/servo/platform/base.py`), `cargo-nextest` 0.9.140 (the version in Servo's workflows) and `cargo-binstall` 1.27.0 (the version `./mach bootstrap` installs, which would otherwise compile it for 4 minutes in each job). Each has its SHA-256 sum in the workflow, for Linux and for Windows where it is used on both. To move one, change the version and the sum together, and keep `cargo-deny` the same in `style.yml` and `dependencies.yml`.
- **What is downloaded and not pinned.** `./mach bootstrap` and `.\mach bootstrap-gstreamer` fetch the system packages (`apt`), the Rust toolchain (`rust-toolchain.toml` names the version), GStreamer (Servo's `servo-build-deps` release, a fixed version, with no sum) and the crates (`Cargo.lock` names versions and sums, and `--locked` enforces them). Those are Servo's own steps, run as Servo runs them. The GStreamer download has no checksum in `python/servo/platform/windows.py`; if you want one, it is a change to that file.
- **Runner.** `ubuntu-24.04` and `windows-2022`, not `ubuntu-latest` or `windows-latest`, so that the image changes only when we say so.
  Each job has a `timeout-minutes`: 10 or 30 for the three fast checks, 120 for `Clippy` and the Linux parts, 150 for the Windows parts.
  The limits of the build jobs are several times what the jobs use, so that a slow runner does not fail a good build;
  a job stuck for longer is cancelled.
  **Each step that runs tests has a `timeout-minutes` of its own** (issues #646 and #1613), so that one that hangs does not hold the runner for the job's whole limit.
  It is about five times the step's usual length, and never under 10 minutes where the step runs the program or compiles (5 for a test of a check in `Style`, which takes seconds; the title bar's step on Windows has 5 too): a compile whose results are not in the build cache takes several times as long.
  For the same reason some steps have more: after a large merge of Servo, `Tests of generated glue with SpiderMonkey` took up to 17 minutes against a usual 2 (25 December 2026), and it has 30.
  Some have less than five times, because the job's own limit or a limit inside the step comes first, above all `Unit tests` on Windows (about 29 minutes, limit 90).
  A new step that runs tests gets a limit too.
  When a step reaches it, GitHub ends the step, says `The action '…' has timed out after N minutes.` and keeps what the step had printed, and the later steps that keep logs still run.
  So that the lines are there, the build jobs set `PYTHONUNBUFFERED`, and a step that writes a program's output to a file passes it on as it comes or ends the program by itself first.
  `job.yml` has no step limit of this kind: the run is started with the job's limit.
  The checks in the window (`--check`, `--check-start-pages`, `--check-tabs`, `--check-tabs-again`, `--check-tabs-restarted`, `--check-downloads`, `--check-place`) and every run with `--screenshot` end by themselves first: each prints every step when it starts, from the start of the program on, and after 180 seconds the program says which step it was in and ends with an error (`preck/shell/src/limit.rs`, tried with a step that hangs on purpose in `preck/shell/tests/check_limit.rs`).
  The two steps that start the program from a copy ("Run both programs from the collected copy", and the step of the release build that unzips the download) wait 210 seconds, longer than that, and have the same `timeout-minutes` of 10.
  On Linux the first step of the page tests that compiles the engine, the window's own unit tests, has 60 minutes; a step added before it takes over that longer limit.
- **A panic fails a check of the window (issue #1361).** A panic ends only its own thread, so the checks in the window, `--check-location`, `--check-system-location` and every run with `--screenshot` note each one and end with an error, whatever the steps showed (`preck/shell/src/panics.rs`, tried in `preck/shell/tests/panics.rs`).
  The known ones are listed by name there, each only where a check brings its cause about. After the step of `--check-tabs-again` that ends drawing on purpose (issue #968), which sends WebRender's scene builder a transaction for a document that it never had: `WRSceneBuilder#0` in `scene_builder_thread.rs`, and a call into WebRender that finds the thread gone, in `render_api.rs`. In a run with `--lose-card` (issue #1221), which takes the graphics card away: `main` in `wgpu_core.rs`, where `wgpu` panics on the lost device and the window catches it.
  Closing a tab or a window does not send that: the painter removes no document while it draws.
  Not seen: a panic in a content process of `--multiprocess`, and the page tests (`cargo test`).
- **The call stacks of a unit test that stands still (Windows, issue #879).** nextest ends a test that stands still, and a test that was ended leaves nothing to look at.
  In the profile `ci` it does so on Windows after 60 seconds, not after 20 as elsewhere (`.config/nextest.toml`): reading a test program takes more than the 8 seconds that would be left.
  So the step `Unit tests` runs `etc/ci/hang_stacks.ps1 -Watch -Tests` beside `mach test-unit`.
  A test program that has run for 12 seconds is read with `cdb -pv`, together with the processes it started (the content processes of a multiprocess test), all at once.
  Only the symbols beside the program are used, so Windows' own frames are named by the nearest exported function.
  If the test then ends by itself before it is 18 seconds old, it was only slow and the text is deleted.
  What is kept is printed by the step "The call stacks of a unit test that stood still", with a warning; `watching.log`, printed there too, names every test that was read.
  A process is paused while it is read, so a slow test takes a little longer.
  It uploads no store.
- **The call stacks of a hang (Windows).** The part with the browser window starts `etc/ci/hang_stacks.ps1` before its first run of the program. It looks every 2 seconds for a `preck-shell` that has run for more than 150 seconds, and keeps the call stacks of all its threads as text, read from outside with the debugger of the Windows kit (`cdb -pv`); the step "The call stacks of a preck-shell that hung" prints them. `uia-dump` gives up on a window after 120 seconds, so the step "Read the window through UI Automation" also keeps the stacks of a `preck-shell` that is still running when `uia-dump` ends with exit code 2 (no window, or it could not be read), before it ends the program. No memory image is made, and nothing of this is in the program ([crash reports, CR7](design/ux/crash-reports.md#41-the-rules)).
- **The start loop (Windows, by hand).** The workflow `Windows start loop` (`.github/workflows/windows-start-loop.yml`) is not a check of pull requests. It builds the window and runs `etc/ci/start_loop.ps1`: 200 starts one after the other and 200 starts 8 at once, with the runs in which a hang was seen. A run that has not ended after 90 seconds is a hang; its call stacks and its last step are kept. It is started from the Actions page or by pushing a branch whose name begins with `start-loop/`, and takes one runner for at most an hour; it has no build cache, so it builds the window from nothing (issue #701). The watcher of the checks (the bullet above) found the cause of that hang on 23 December 2026: one statement read the preferences twice and held the lock of the first reading, so a change that came in between stopped both. It is mended (`pref!` lets go of the lock before it gives the value back; `components/config/tests/pref_lock.rs` holds it to that). The watcher and the loop stay, for the next hang.
- **Gitea runners later.** The steps are plain shell (PowerShell on Windows), plus `actions/checkout`, which Gitea's runners (built on `act`) can also run. The only GitHub specifics are `$GITHUB_PATH`, `$RUNNER_TEMP` and the `github.*` expressions, which `act` supports. The Linux jobs download tools for Linux on x86-64 and use `apt`, `sudo` and `xvfb-run`, so the runner must be that; the line that moves the `apt` mirror is guarded and does nothing where the file it edits does not exist. The Windows job relies on what GitHub's `windows-2022` image has installed (CMake, Ninja, LLVM, Visual Studio's build tools, `rustup`), which a Gitea Windows runner would have to provide as well. Nothing here has been tried on Gitea.

## Jobs by hand

The workflow `Job` (`.github/workflows/job.yml`, issue #758) runs one script of a branch on GitHub's standard machines, which are free for a public repository. It is for long work that is no check of a pull request: mutants, Web Platform Tests before and after a change, a probe that has to find a fault. It starts only by hand (`workflow_dispatch`) and no ruleset requires it.

**Everything about it is public**: the branch, the script, the inputs, the log, the summary and the results. Put nothing into them that may not be read by anyone: no secret, no private address or path, nothing that belongs to other people.

**Start it.** Push a branch whose name begins with `job/`, holding your script, and start the workflow on that branch:

```
git push origin HEAD:refs/heads/job/mutants-broker
gh workflow run job.yml --ref job/mutants-broker -f commit="$(git rev-parse HEAD)" \
  -f script=etc/job/mutants.sh -f system=linux -f minutes=120 -f parts=8
gh run list --workflow job.yml --branch job/mutants-broker
gh run watch <run>
gh run download <run> --dir results
git push origin --delete job/mutants-broker
```

The branch must be made from a `dev` that has the workflow. On any other branch, `dev` included, the run is refused: a run for a push to `dev` is the one whose stores the checks take, and a script has no business there. On the Actions page, choose the `job/` branch in "Use workflow from".

| Input | What it is |
| --- | --- |
| `commit` | The full SHA of the commit that is checked out. It need not be the head of the branch, nor hold the workflow. |
| `script` | The path of a `.sh`, `.py` or `.ps1` file in that commit. `.sh` runs in bash (Git's bash on Windows), `.ps1` in PowerShell. |
| `system` | `linux` (`ubuntu-24.04`), `linux-arm` (`ubuntu-24.04-arm`, aarch64) or `windows` (`windows-2022`). |
| `minutes` | The time limit of the script, 1 to 300; 60 if not given. A script that reaches it is ended with everything it started, and the exit code is 124. The job has 45 minutes more for the set-up and the upload. |
| `parts` | 1 to 100, 1 if not given. So many jobs run the script side by side. |

**What the script finds.** It runs in the root of the checkout with `JOB_PART` (from 1), `JOB_PARTS`, `JOB_SYSTEM` and `JOB_RESULTS`. With `parts`, the script takes its share of a long list itself, for example `cargo mutants --shard $((JOB_PART - 1))/$JOB_PARTS`, or every `JOB_PARTS`th directory of Web Platform Tests. What it writes into `$JOB_RESULTS` is kept; a `summary.md` there is shown on the run's page. The tools of the build workflows are installed (`uv`, `cargo-nextest`, `sccache`, and on Linux `cargo-binstall`), `./mach bootstrap` has run on Linux, the crates are fetched on Windows (a script that needs GStreamer runs `.\mach bootstrap-gstreamer`). The checkout is one commit deep: a script that needs another one fetches it (`git fetch --depth 1 origin <SHA>`).

**Compiled crates** come from the store of the unit tests' part ([The parts' own stores](#the-parts-own-stores-issue-592)), which a job fetches and never uploads; on `linux-arm` none is fetched, because the checks build for x86-64 only, so a build there starts from nothing. The compiler settings of the build workflows are set, except `RUSTFLAGS`: the checks build with `RUSTFLAGS="-D warnings"`, and only a build with the same value takes their compiles from the cache.

**Disk.** On Linux the programs of the image that a build does not use are deleted first, as in the checks, and on Windows the Android SDK. A debug build of the engine and of the window fits.

**What is kept.** One artefact for each part, `job-part-<n>`, for 7 days: `job.log`, `exit_code.txt` and what the script put there. The run's page shows the exit code, the minutes, `summary.md` and the last lines of the log. A part whose script did not end with 0 is red.

**The branch goes when its run has ended (issue #1286).** `python3 etc/ci/job_branches.py` deletes the branches whose name begins with `job/` if every run on them, of any workflow, has ended, and each was cancelled or ended more than 24 hours ago. A cancelled run therefore does not hold its branch for those 24 hours. A branch with a run that waits or runs stays, and so does one with no run for the commit it points to (it may just have been pushed); no other branch is looked at. The project calls it once a day, with `gh` signed in to an account that may delete branches; nothing in this repository starts it. `--dry-run` prints every `job/` branch with what would happen to it and why, and changes nothing. The log and the results of a run do not need the branch: `gh run view` and `gh run download` work without it for as long as GitHub keeps them. To run a deleted branch's script again, push the branch again.

**At most 16 of these jobs run at once**, over all runs, not counting those on `linux-arm`, which have one group of their own and so run one at a time, so that the checks of pull requests keep their places (on 23 December 2026 at 21:22 CET GitHub ran 107 jobs of this repository at once and 80 waited). Each job waits in one of 16 concurrency groups, its **place** (`queue: max`, up to 100 waiting in each). When a run starts, each of its parts takes the place with the least work before it: the sum of the time limits of the running and waiting parts of this workflow there. The job `Plan` reads them from GitHub, for which it, and no other job, has `actions: read`; a part's name says its place and its job's time limit (`Part 2 (place 7, 105 min)`), and a part of a branch whose `job.yml` is older and names no place is counted in the place of its run number among the first ten, with 105 minutes. A branch made before there were 16 places still uses the first ten only. If the list cannot be read, each part takes the place of its run number and the log of `Plan` says so. A place is chosen once: a part does not move when another place gets free earlier, and runs started within seconds of each other do not see one another. The work of the workflow's own steps is in `etc/ci/job_run.py`; `python3 etc/ci/job_run.py --self-test` tries it, and the `Style` check runs that.

## The build cache

<a id="the-parts-own-stores-issue-592"></a>
`sccache` keeps the compiled crates between runs, one store for each part of the build workflows. How it works, what is stored and how to clear it: [The build cache](checks/build-cache.md).

## How long they take

The checks start together, so the time a contributor waits is that of the slowest, which is a part of one of the two build and test workflows (18 to 24 minutes, [before and after issue #477](checks/history/times.md#before-and-after-issue-477)). The figures of earlier runs, of time, memory and disk, are in [history](checks/history/times.md).

**What we propose if a Windows run fails for lack of memory** (none of this has been tried or measured, and none of it weakens what is built), in this order: fewer compiler jobs for the build and for compiling the tests, with `.\mach build -j 3` and `CARGO_BUILD_JOBS=3` set for `.\mach test-unit` (cargo reads that variable), which is slower and keeps fewer compiler processes in memory at once; then no debugging information at all, `CARGO_PROFILE_DEV_DEBUG=0` instead of `line-tables-only`, which makes the object files and the linker's work smaller. The jobs have not been changed, because [the four passing runs](checks/history/times.md#runner-usage) do not show that either is needed, and each costs minutes on one of the two slowest checks. A failure for lack of memory should be reported in the pull request that finds it, with the run's number, and the fix made in its own pull request.

**Disk.** The Linux and the Windows runner have room left, but not for ever: `target/` will grow as we add crates and as Servo grows. If a job runs out, say so in the pull request that finds it, and propose a fix. The options for disk, none of them tried here and none of them weakening what is built: no debugging information at all (`CARGO_PROFILE_DEV_DEBUG=0`, which makes `target/` smaller); deleting what the runner image carries and we do not need (`/usr/local/lib/android`, `/usr/share/dotnet` and `/opt/ghc` on `ubuntu-24.04`, which Servo's workflows clear with a third-party action that we do not use). Dropping a test or a platform would weaken the checks, and is not on that list.

## Other pages

What the other checks and workflows do:

- [Dependencies](checks/dependencies.md)
- [Sign-off](checks/sign-off.md)
- [The Windows download](checks/windows-download.md)
- [Releases](checks/releases.md)
- [Code scanning](checks/code-scanning.md)
- [The build cache](checks/build-cache.md)
- [Clippy](checks/clippy.md)
- [Documents only](checks/documents-only.md)
- [The servers that a check starts](checks/servers.md)
- [What the steps of the Style check do](checks/style-steps.md)
- The two builds: [the parts](checks/build/parts.md), [Linux](checks/build/linux.md), [Windows](checks/build/windows.md), [the Windows tree of the browser window](checks/build/windows-tree.md)
- [Branch protection](checks/branch-protection.md)
- [How we know that nothing runs for `servo-upstream`](checks/servo-upstream.md)
- Tests of a crate: [ipc-channel-fork](checks/tests/ipc-channel-fork.md), [preck-fonts-check](checks/tests/preck-fonts-check.md), [preck-js](checks/tests/preck-js.md), [preck-process](checks/tests/preck-process.md), [preck-shell](checks/tests/preck-shell.md), [script_tests](checks/tests/script_tests.md), [servo-script-bindings](checks/tests/servo-script-bindings.md)

What only tells the past:

- [The build cache: figures and measurements](checks/history/build-cache.md) (issues #403 and #592).
- [How long the checks took](checks/history/times.md), with the memory and disk they used.
- [How the Sign-off exceptions were tried](checks/history/sign-off.md).

## Branch protection

The rulesets of `dev` and `main`, the commands that change them and what each setting does: [Branch protection](checks/branch-protection.md).

## A chain of pull requests

Pull requests that are all reviewed and change the same lines can run their checks side by side, in place of one after the other:

- The later one takes the branch of the earlier one in, before that is on `dev`, and settles the conflict there.
- The earlier one lands with a **merge commit** and not as a squash. git then knows that the later branch holds it already. After a squash it does not know that, and neighbouring lines conflict again, which costs the later one all its checks (it happened to pull request 985 after 1049).
- The later branch must have exactly one merge base with `dev` (`git merge-base --all origin/dev <its head>` prints one line): GitHub refuses a branch with two, although git merges it cleanly. So it takes in neither `dev` nor `main` by itself while it waits.
- Each commit of a chain needs its own `Signed-off-by` line, because all of them come to `dev`.
- The order is kept, and before the later one lands, `git diff origin/dev <its head>` shows only its own changes and what `dev` has gained.
- When a pull request of a chain was squashed by mistake, a merge with `git merge -s ours <its last head>` on top of `dev`, landed as a merge commit, tells git the same afterwards. It must not change a file that the squash brought: the squash has the tree that a merge would have had.

## Sources

- cargo-deny 0.20.2: https://github.com/EmbarkStudios/cargo-deny/releases/tag/0.20.2
