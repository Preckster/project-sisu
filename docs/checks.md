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
- `A limit on every step that runs tests (etc/ci/check_step_limits.py)`: each such step has a `timeout-minutes` ([What every workflow has in common](#what-every-workflow-has-in-common)).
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

**No new C or C++ unseen** (issue #1244): every crate that can bring C, C++ or assembly into a program is on a list ([what the step does](checks/dependencies.md#no-new-c-or-c-unseen)).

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

`./mach test-unit` runs the tests of Servo's crates and covers none of the crates under `preck/`, so each of those has a `cargo test` step of its own in the workflow. Each crate has a page with a table that has one row for each command, in alphabetical order of the command, so that a pull request that adds a test adds a row of its own and does not touch the rows of another. A command is written as the workflow runs it, less `--locked` and `-- --nocapture`. `etc/ci/check_checks_doc.py`, a step of [Style](#style), fails if these tables and the `cargo test` steps of `.github/workflows/build-linux.yml` and `build-windows.yml` disagree, in the commands, in the systems or in the order. **To add a test:** add its step to the workflow (where its command falls in the alphabetical order) and one row to the table on the crate's page. A crate with no page yet gets one, and a line in this list.

- [`ipc-channel-fork`](checks/tests/ipc-channel-fork.md) (our fork)
- [`preck-blocker`](checks/tests/preck-blocker.md)
- [`preck-broker`](checks/tests/preck-broker.md)
- [`preck-dom-trial`](checks/tests/preck-dom-trial.md)
- [`preck-fonts-check`](checks/tests/preck-fonts-check.md)
- [`preck-headless`](checks/tests/preck-headless.md)
- [`preck-js`](checks/tests/preck-js.md)
- [`preck-js-measure`](checks/tests/preck-js-measure.md)
- [`preck-media`](checks/tests/preck-media.md)
- [`preck-process`](checks/tests/preck-process.md)
- [`preck-shaping-check`](checks/tests/preck-shaping-check.md)
- [`preck-shell`](checks/tests/preck-shell.md)
- [`preck-uia-check`](checks/tests/preck-uia-check.md)
- [`script_tests`](checks/tests/script_tests.md)
- [`servo-script-bindings`](checks/tests/servo-script-bindings.md)

#### Web platform tests on Boa

The Linux part `servoshell on Boa` runs four directories of them and compares with a list of what fails: [Web platform tests on Boa](checks/web-platform-tests.md).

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
  A new step that runs tests gets a limit too: `etc/ci/check_step_limits.py`, a step of `Style`, fails without one. It knows such a step by the words of its command, and names the few that need no limit, with the reason.
  When a step reaches it, GitHub ends the step, says `The action '…' has timed out after N minutes.` and keeps what the step had printed, and the later steps that keep logs still run.
  So that the lines are there, the build jobs set `PYTHONUNBUFFERED`, and a step that writes a program's output to a file passes it on as it comes or ends the program by itself first.
  `job.yml` has no step limit of this kind: the run is started with the job's limit.
  The checks in the window (`--check`, `--check-start-pages`, `--check-tabs`, `--check-tabs-again`, `--check-tabs-restarted`, `--check-downloads`, `--check-place`) and every run with `--screenshot` end by themselves first: each prints every step when it starts, from the start of the program on, and after 180 seconds the program says which step it was in and ends with an error (`preck/shell/src/limit.rs`, tried with a step that hangs on purpose in `preck/shell/tests/check_limit.rs`).
  The two steps that start the program from a copy ("Run both programs from the collected copy", and the step of the release build that unzips the download) wait 210 seconds, longer than that, and have the same `timeout-minutes` of 10.
  On Linux the first step of the page tests that compiles the engine, the window's own unit tests, has 60 minutes; a step added before it takes over that longer limit.
- **A panic fails a check of the window** (issue #1361): [which runs, and why](checks/tests/preck-shell.md#a-panic-fails-a-check-of-the-window).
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
