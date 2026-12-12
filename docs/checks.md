<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Automated checks and branch protection

Every pull request to `dev` or `main` of `Preckster/project-sisu` is checked for code style, for dependencies and their licences, for a sign-off on each commit, for Rust lints, and for whether the browser builds and passes its tests on Linux and on Windows. The same six checks run again on every push to `dev` or `main`. Pull requests land on `dev`, and `main` moves only at a release, which is a pull request from `dev` into `main` (`docs/decisions/0002-dev-and-main.md`). This page says what each check does, how to run the same thing on your own machine, how long they take, and which branch protection settings make them binding.

The workflows follow `docs/decisions/0001-servo-fork-layout.md`, section 6 ("What must be true before #4 adds our workflows" and "What our checks are built from"), and `docs/decisions/0002-dev-and-main.md` for the two branches. The three build and test jobs are the work of issue #16; how to build by hand is in [building.md](building.md).

## The six checks

| Check (the name branch protection uses) | Workflow file | What it looks at | Typical run time |
| --- | --- | --- | --- |
| `Style` | `.github/workflows/style.yml` | Servo's tidy lints, the formatting of Rust, Python and TOML files, the lists of files that call the JavaScript engine directly, the contrast of the window's colours, the claims the documents make about screen readers, and the licence header on every file of ours | 2 min 10 s |
| `Dependencies` | `.github/workflows/dependencies.yml` | Licences, banned crates, security advisories and sources of every crate in `Cargo.lock`; that no code that a content process on Windows could reach calls `OpenProcess`; and that the three licence pages are what `cargo-about` writes for the current `Cargo.lock` | 6 min 50 s (1 min 15 s of it before the licence pages; the pages add 5 min 30 s, see [Dependencies](#dependencies)) |
| `Sign-off` | `.github/workflows/sign-off.yml` | The commit messages of the pull request | 10 s |
| `Clippy` | `.github/workflows/clippy.yml` | Rust's lints (`./mach clippy`) over the whole workspace | 8 min |
| `Linux build and test` | `.github/workflows/build-linux.yml` | A debug build of servoshell on Ubuntu, its smoke test, the script tests and the unit tests | 15 to 20 min |
| `Windows build and test` | `.github/workflows/build-windows.yml` | A debug build of servoshell on Windows (without GStreamer), its smoke test and the unit tests | 21 to 35 min |

The names are the `name:` of each job. There is one job in each workflow and no matrix, so the name of the job is also the name of the check on GitHub. Do not rename a job without changing the branch protection with it.

None of the six has a `paths:` filter. A required check that a filter skips never reports, and a pull request that waits for it can never be merged. The six therefore run on every pull request, whatever it changes, a change to documents included.

A seventh workflow, `.github/workflows/release-build.yml`, is **not** one of the six and is not a required check: it does not run for pull requests or pushes, only when a release is published (or by hand), and it attaches a Windows zip of the browser window to that release ([Releases](#releases)).

### Style

**What it does.** It runs six things, in this order: the check on direct engine calls (below), the check that this page and the workflows agree about the tests of each crate (below), the check of the window's colours and sizes (below), the check of what the documents claim about screen readers (below), the check on licence headers (below), then `./mach test-tidy --no-progress --all`, which is the command Servo's own lint workflow runs for its tidy step.[1] Reading `python/servo/testing_commands.py` shows that `test-tidy` does all of this:

- Servo's file rules: licence headers, line length, trailing whitespace, file endings, Rust source rules, WebIDL and specification links.
- `ruff check` (Python lints) and `pyrefly` (Python types).
- The lint of the Web Platform Tests files, with `flake8`.
- `cargo-deny`, with `deny.toml`. This is the same check as the `Dependencies` job, so a disallowed licence turns both red.
- The co-author check on the git history. `disallowed-coauthors` in `servo-tidy.toml` is now empty, so it never reports anything here.
- The formatting of Rust (`cargo fmt --check`), of Python (`ruff format --check`) and of TOML (`taplo fmt --check`).

**Direct engine calls.** The first step is `python3 etc/ci/check_engine_calls.py`. It reads source files and needs no Rust toolchain, no build and no packages: it uses the `python3` that the runner image has, and it takes about a second. It comes before the downloads so that it fails at once. The step belongs to `Style` and not to `./mach test-tidy`, so that it does not wait for the tools, and so that it runs without `./mach bootstrap`.

- **What it counts.** The Rust files of the four scripting crates (`components/script`, `script_bindings`, `script_webcrypto` and `script_webgpu`) that use `js::rust::wrappers2`, `js::rust::wrappers` or `js::glue`: the modules that hold the functions of SpiderMonkey's own API. These are the files a replacement engine would have to supply or rewrite. It finds them with the counter that produced the plan's figures, `docs/design/boa-swap/measure/js_surface.py`, which it loads, so the two cannot disagree. There are two groups, each with its own list:
  - **Files that import from those modules**, as `use js::glue::f;` or `use js::rust::{wrappers2, HandleObject};` (an import of the module itself counts too, because it lets the file call `wrappers2::f(..)`). There are 49 of them, which is the figure of the plan (`docs/design/boa-swap.md`, section 2.1). They are on `etc/ci/engine_calls.txt`.
  - **Files that call them by path without importing from them**, as `js::rust::wrappers2::f(..)`, `rust::wrappers2::f(..)` or `wrappers2::f(..)` outside a `use` statement. The plan did not count them, because it counted imports; they are as direct a use of the engine, and Servo writes some calls this way. There are four today (`function.rs`, `workerglobalscope.rs`, `init.rs` and `script_bindings/js.rs`), on `etc/ci/engine_calls_by_path.txt`. A file that does both is on the first list only. Lines that begin with `//` are not read.
- **The lists.** Each holds its files one path to a line, in sorted order.
- **When it fails.** It names the file, and exits with an error, if a file that is on neither list belongs on one (a new direct use of the engine, by an import or by path), or if a file on a list no longer belongs there (or no longer exists), or if a list holds a path twice or is out of order. For the first case, prefer a safe wrapper in `preck-js` or `components/script_bindings/js.rs`; add the file to the right list only if the call has to stay, and say why in the pull request. The second case is good news: take the file off the list. A file that moves from one group to the other (for example, one that adds a `use` for calls it made by path) appears in both messages, and moves from one list to the other.
- **The monthly merges of Servo.** The check runs on the merge pull request like any other. If Servo's new code adds a file that calls the engine directly, by either form, the check fails and the merge pull request adds the file to the right list, with a line in its description. A merge that makes either list longer is therefore always noticed and written down.
- **The figures.** Every run prints the figures of section 2.1 of the plan, so that they can be read in the log of the `Style` check and followed over time: the files with a `use js::` statement (797), the distinct items imported (571), the share of all imports made by the 8 most imported items (51.7%; the plan's "50%" is the half that these 8 are the fewest items to reach, which the check prints on its own line), the 49 files that import from the engine's API, and the 4 that call it by path.
- **Run it yourself**, from the root of any checkout, in about a second: `python3 etc/ci/check_engine_calls.py`. After a deliberate change, `python3 etc/ci/check_engine_calls.py --write` rewrites both lists from the source, and the difference shows in the pull request.

**The tests of each crate.** The second step is `python3 etc/ci/check_checks_doc.py`. It reads this page and the two build workflows, with the same `python3` and in about a second, and compares the `cargo test` commands the workflows run with the rows of the table [Tests of each crate](#tests-of-each-crate). It exits with an error, naming the command, if a workflow runs a command that has no row, if a row names a command that no workflow runs, if a row and the workflows disagree about Linux or Windows, or if the rows (or the steps in a workflow) are out of alphabetical order or hold a command twice. To add a test of a crate, add its step to the workflow and its row to the table; the two lines are the whole change to this page. It was chosen over generating the table from the workflows because the table also says what each test is for and why it is Linux only, which a script cannot know, and because a row written by hand is a line that a pull request adds and that no other pull request touches. **Run it yourself**, from the root of any checkout: `python3 etc/ci/check_checks_doc.py`.

**Colours and sizes of the window.** The third step is `python3 etc/ci/check_palette.py --self-test` and then `python3 etc/ci/check_palette.py` (issue #82). It reads `preck/shell/palette.toml`, the one file that the window's colours and sizes are built from (`preck/shell/build.rs` writes it out as Rust, so the code and the check read the same lines and cannot drift), with the `python3` of the runner and in a fraction of a second. For the light, the dark and the high-contrast variant it fails if any pair of text and background in the file's `[text-pairs]` is under 4.5 to 1, or any edge or ring in `[edge-pairs]` is under 3 to 1 against what is next to it (WCAG 2.2, success criteria 1.4.3 and 1.4.11); if a control is under 24 logical pixels high or the focus ring under 2 wide; if a colour is in no pair, or the three variants do not have the same colours; and if the table that gives the high-contrast colours of Windows' own makes a pair that Microsoft does not name as one to use together. `--self-test` changes the file in memory in fifteen ways and fails unless the check fails each time. [The palette](design/ux/palette.md) says what each colour is for. **Run it yourself**, from the root of any checkout: `python3 etc/ci/check_palette.py`; it prints every pair with its ratio. To see it fail, make one colour in the file faint and run it again.

**What the documents claim about screen readers.** The fourth step is `python3 etc/ci/check_accessibility_claims.py --self-test` and then `python3 etc/ci/check_accessibility_claims.py` (issue #159). It reads the documents and the source the project wrote itself (the README, the roadmap, `docs/`, `preck/`, `etc/` and `.github/`, not Servo's pages and not the licence texts), with the `python3` of the runner and in a fraction of a second, and does two things. (1) It looks for the claims that [section 8 of the study of what a page gives a screen reader](design/accessibility-page-content.md#8-how-honest-a-claim-can-be) says would be untrue while pages cannot be read or filled in: "screen-reader ready", the word "accessible", and "works with" followed by the name of a screen reader. Every place where one is found has to be covered by a line of `etc/ci/accessibility_claims_allowed.txt`, which names the file, the words of the line and why it is not a claim about pages (a quotation, the title of another project's issue, the sentence that says the claim would be untrue). A new use fails until it is argued for, and a line that covers nothing any more fails, so the list shrinks with the text. (2) It reads the statement of what works, the paragraph of section 8, and fails if it is not word for word in the README, in `docs/shell.md` and in `docs/design/accessibility-route.md`, or if the note for the monthly merge (the head of the expected file of [the page census](#the-page-census)) does not name each of those places and the source. `--self-test` tries both on made-up input. **Run it yourself**, from the root of any checkout: `python3 etc/ci/check_accessibility_claims.py`.

**Licence headers.** The fifth step is `python3 etc/ci/check_licence_headers.py` (issue #182). [CONTRIBUTING.md](../CONTRIBUTING.md#licence-and-file-header) says that every new file of ours carries the header, and [licences.md](licences.md) says which files are ours; this step is what keeps both true. A file of ours is a path that the commit has and Servo's branch `servo-upstream` has not, so a file that Servo wrote is never looked at, whatever it holds. The step fetches the paths of `servo-upstream` (no file contents, a few seconds), then reads the first 25 lines of each file of ours. It exits with an error, naming the file, when a file of ours has not got both the line `Copyright (c) Preck.Dev` and the notice of Exhibit A of the licence in a comment, in any comment style, unless one of these holds:

- the file is binary (it holds a zero byte), so it cannot carry a comment;
- a line of `etc/ci/licence_header_exceptions.txt` covers the file. Each line is `pattern | reason`. The patterns are the kinds of file that [licences.md](licences.md) says cannot carry a header (result files, expected-output and golden files, `.gitignore` files, JSON and CSV data) and the paths of files that came from other projects, which keep their own licence. A line that covers no file of ours any more fails the check too, so the list shrinks with the tree. Do not add a line to make a new file pass: put the header on the file.

The short form of notice that some files had (`Copyright (c) Preck.Dev. MPL 2.0.`) does not pass: the notice must be the whole one. In the monthly merge of Servo, the files that Servo has added are on `servo-upstream` once that branch has been brought up to date, which comes first, so they are not read. `--self-test` runs the script's own reading and matching on made-up input. **Run it yourself**, from the root of a checkout that has `servo-upstream` (`git fetch origin servo-upstream`), in about a second: `python3 etc/ci/check_licence_headers.py`. It judges the files of the commit that is checked out, so run it after `git commit`; `--upstream REF` names another reference than `origin/servo-upstream`.

**Why there is no separate `./mach fmt --check` step.** `./mach fmt --check` runs the same three formatters (`format_python_files_with_ruff`, `format_toml_files_with_taplo` and `format_with_rustfmt` in the same file) that `./mach test-tidy` already runs, so a second step would only repeat them.

**Left out on purpose: `./mach clippy`.** Servo's lint workflow also runs clippy. Clippy compiles every dependency, which makes it a build and far slower than this job, so it has a job of its own, [Clippy](#clippy), next to the build jobs.

**How the runner is prepared.** `uv`, `taplo` and `cargo-deny` are downloaded from their projects' GitHub releases at pinned versions and checked against a SHA-256 sum written in the workflow before they are unpacked. The Rust toolchain is the one named in `rust-toolchain.toml`, installed with `rustup` with only the `rustfmt` component (the other components in that file are for builds). The Python packages come from `uv.lock`, through `./mach` itself.

**Run it yourself.** After `./mach bootstrap` (once):

```sh
./mach test-tidy --no-progress --all   # exactly what the check runs
./mach test-tidy                       # quicker: only files that changed
./mach fmt                             # fixes the formatting problems it reports
```

### Dependencies

**What it does.** It runs `cargo deny --locked --all-features check`, with the `deny.toml` in the repository. That is four checks in one:

- **licenses:** every crate has a licence on the `allow` list in `deny.toml`;
- **bans:** no crate on the `deny` list, and no second version of a crate unless it is on the `skip` list;
- **advisories:** no known security advisory against a crate, except those in the `ignore` list;
- **sources:** crates come from crates.io, or from the `servo` organisation on GitHub.

The flags are the ones `./mach test-tidy` passes, so that the two never disagree. `--locked` makes the check fail instead of changing `Cargo.lock`.

**One list of licences, and the rule for a new entry.** Two files hold the accepted licences: `allow` in `deny.toml`, which is the check, and `accepted` in `about.toml`, which is what the licence page (`resources/resource_protocol/license.html`) accepts. They are the same list. Change both in one pull request, and do not add to one only. Every entry other than MIT, Apache-2.0, BSD and ISC has a comment in `deny.toml` that names the package or packages that need it. A pull request that adds an entry:

- names the package that needs the licence (and the comment says so);
- says that the licence allows commercial use and does not ask for the source of the whole program (as MIT, Apache-2.0, MPL-2.0 and the licences of fonts do not), and says how it knows, with a link to the licence text;
- for a licence of the GPL family (GPL, LGPL, AGPL), has a decision record in `docs/decisions/` first, because such a licence may ask for more than a notice. A package that offers one of these next to a permissive licence (`MIT OR GPL-2.0-only`) does not need an entry: `cargo deny` takes the permissive choice.

An entry that no package needs any more is taken out in the same way, in both files.

**The licence pages are what `cargo-about` writes now.** The second-to-last step of the job is `python3 etc/ci/licence_pages.py check` (after its own `--self-test`, and after a step that installs `cargo-about` at the pinned version from the project's release, checked against a SHA-256 sum written in the workflow). The licence pages are checked in, one for each program that is published (issue #189; [building.md](building.md#how-the-licence-pages-are-made) says which and why they are checked in and not made in the build). The check:

- **writes each page again** with `cargo about generate --locked --fail`, from the program's own manifest and features, and compares it with the file that is checked in. It fails, and prints the first lines that differ, if they are not the same. It also fails if a page does not list the packages it must (`servo` and `servoshell` on the page of servoshell; `servo`, `preck-shell` and `iced` on that of preck-shell; `preck-headless` on that of preck-headless) or lists one it must not (the engine's packages on the page of preck-headless), so that a page that came out empty or from the wrong manifest does not pass. A package counts only when a licence of the page links to it as `>name 1.2.3<`; the words of the template (`servo.org`, `<code>mozjs_sys</code>`) do not count, and the self-test shows a page that has those words and no such package failing;
- **leaves out of each page what belongs to a package that the program does not have.** The template marks those parts with `<!-- if-package NAME -->`, `<!-- else -->` and `<!-- end-if -->`, and the script takes the markers out. The parts are the sentence that says the program is built on Servo (preck-headless starts servoshell and says so instead), and, for each of the libraries that are not Rust crates (SpiderMonkey's own, AWS-LC, ANGLE, zlib, Zstandard, OTS, GLSL Optimizer, SQLite, jemalloc, FreeType and libpng), its text, which stays only on the pages of a program that lists the crate that holds it. The page of preck-headless therefore has none of them and none of the words "in every build". The check fails if one of them is on that page;
- **writes, without keeping them, the page of a build with the `boa` feature and of one without it** (`preck-js`, which is where the feature is). The first must hold `boa_engine` with the line "Copyright (c) 2019 Jason Williams", and `wasmtime` with the text of the Apache License 2.0 with the LLVM exceptions; the second must hold neither. No program turns the feature on yet, so this is what shows that a program that does will list Boa;
- **fails when `cargo-about` is not the version the tree is written for** (`CARGO_ABOUT_VERSION` in the script), because another version can write another page;
- **needs no build.** It reads `Cargo.lock` and the manifests, and the crates in Cargo's cache; `cargo-deny` has put them there just before.

A pull request that adds or updates a dependency, changes a feature of a published program, or changes `about.toml` or `etc/about.hbs`, and does not write the pages again, fails here. **Run it yourself:** `python3 etc/ci/licence_pages.py check`. **To make it pass,** `python3 etc/ci/licence_pages.py write` and commit the three pages. `python3 etc/ci/licence_pages.py fill <tag>` is not part of the check: a release build runs it to put its tag into the pages before it compiles (docs/releasing.md, step 2).

**Advisories change without a change to our code.** The advisory database is fetched afresh at each run. A new advisory can turn this check red on a pull request that touches nothing. Deal with it in a pull request of its own: update the crate, or add the advisory number to `ignore` in `deny.toml` with a comment saying why it is safe, as Servo does.

**Run it yourself.**

```sh
cargo install cargo-deny --version 0.20.2 --locked   # or: ./mach bootstrap
cargo deny --locked --all-features check
cargo deny --locked --all-features check licenses    # one of the four, for speed
```

**No `OpenProcess` where a content process could reach it.** The second step is `python3 etc/ci/check_no_openprocess.py` (after its own `--self-test`). A content process on Windows is to run under a token that cannot open any other process ([decision record 0004](decisions/0004-windows-transport.md), issue #91), so code that it runs must not call `OpenProcess`: the call would fail there, or it would work because the lockdown has a hole.

- **What it reads.** It asks Cargo (`cargo metadata --locked`, for the target `x86_64-pc-windows-msvc`) for the workspace's members and every crate that they depend on through ordinary dependencies; build dependencies and the dependencies of tests are left out. It reads every `.rs` file of those crates, and of the members their tests and helper programs as well. It needs the crates in Cargo's cache, which is why it runs after `cargo deny`, and no build.
- **What it looks for.** The word `OpenProcess`, and `NtOpenProcess` and `ZwOpenProcess`, the system call under it, outside `//` comments. `OpenProcessToken` is another function and another word.
- **The list.** Every place where the word stands has to be covered by a line of `etc/ci/openprocess_allowed.txt`: the crate, the files, and the reason why a content process cannot reach a call from there (a declaration in a crate of bindings; a program that is never a content process). The check prints each line with the number of places that it covers.
- **When it fails.** With the word in a file that no line covers, it names the crate, the file and the line. Remove the call. Add a line to the list only if a content process cannot reach the call, and say why in the line; the list is not a way to make the check pass. It also fails when a line covers nothing any more, so that the list shrinks with the code.
- **What it does not see.** C and C++ code (SpiderMonkey, and the libraries that servoshell loads), and a function that is looked up by a name put together at run time. It reads more Rust than a content process runs, so it can ask for a reason where there is no danger, and not the other way round.
- **The program itself is read too.** `Windows build and test` has a step after the build, "Check that servoshell.exe does not import OpenProcess". A content process is `servoshell.exe`, so the step lists the program's import table with `llvm-objdump -p` and fails when `OpenProcess`, `NtOpenProcess` or `ZwOpenProcess` is in it. That covers the C and C++ code that is linked into the program, which the source check does not read. It does not cover the libraries that the program loads: the step prints which of the libraries beside the program import the function and requires nothing of them (when the step was added: `gio-2.0-0.dll` and `libwinpthread-1.dll`, which came with GStreamer; since issue #269 the programs are built without GStreamer and no library of it is beside them, so those two are gone from the list, and what is left to read is ANGLE and Microsoft's runtime. The lockdown of issue #96, whose [work list](design/process-lockdown-windows.md#7-the-work-list) had them as item 6, no longer has them to deal with in a published build). Nor does it cover a function that is looked up by name at run time.
- **Run it yourself**, in a checkout whose crates Cargo has fetched (`cargo fetch --locked`): `python3 etc/ci/check_no_openprocess.py`. It takes a few seconds.

### Sign-off

**What it does.** Every commit that the pull request adds must have a line like this in its message, as `git commit -s` writes it:

```text
Signed-off-by: Your Name <you@example.org>
```

The line must have a name and an address in angle brackets. Which name and address to use is in `CONTRIBUTING.md`, under "Sign-off": a name you are known by and an email address you control, and a GitHub no-reply address is accepted. The check does not compare the line with the author of the commit.

**Which commits it looks at.** Only the pull request's own commits: those reachable from the tip of the branch that are not reachable from the base branch (`dev`, or `main` for a release) and not reachable from `servo-upstream`. Servo's history is never looked at: of the 59,811 commits in `main` when the fork was made, only 12,820 carry a sign-off, and none of them is ours to change (decision record, section 1, and the entry for #4 under "Consequences for other issues"). Merge commits made by a person inside the pull request count, and need a sign-off like any other.

On a push to `dev` or `main`, the check looks at the commits that the push added, with merge commits left out: GitHub writes the merge commit of "Create a merge commit" itself, and it may carry no sign-off. The check on a push is a safety net, since the pull request has already been checked.

**A release pull request (from `dev` into `main`) is read the same way as a push.** It carries every commit that `dev` has gained since the last release. Among them are the merge commits that GitHub wrote on `dev` when it merged a monthly merge of Servo, and those have no sign-off. Each commit was checked on its own pull request into `dev`, so for a pull request whose base is `main` the check leaves merge commits out, and it still leaves out everything on `servo-upstream`. Only our own commits are looked at, however many Servo commits the release brings. Every other pull request, with `dev` as its base, counts merge commits too.

**How it reads the history.** It fetches the whole history without file contents (`fetch-depth: 0` and `filter: tree:0`) and checks out only the `.github` directory, so it takes about ten seconds. It reads commit messages as data and never puts them into a command line.

**Three commits that are accepted by id (issues #161 and #122).** Three squash merges on `dev` have no `Signed-off-by` line: `e2be147edaad4d34a421341ae35cacc4e4d9adb6` (pull request #64, "A minimal browser window in Iced"), `23a1b68cb8110b44f4e291838ecaa74e39745bbf` (pull request #62, "Fonts: plan the replacement of FreeType with Skrifa") and `3338b1ad231b17a74d02fcd26d29078e52de57b1` (pull request #197, "Put the licence texts, SOURCE.txt and a licence check into the Windows download"). Each pull request's commits were signed off, and the check had passed on all three. For the first two, GitHub used the pull request's description as the message of the squash and the trailers were not carried over. For the third, the call in the merge command that reads the commits answered HTTP 503, the message was built without the trailers, and the merge went ahead; the merge command now stops in that case (`CONTRIBUTING.md`). `dev` cannot be rewritten, and a release pull request into `main` carries all three commits, so the check would have failed on the first release.

- **The record.** `etc/ci/sign-off-exceptions.txt` holds the three full ids, the pull request of each, the commits each squash holds and the `Signed-off-by` line of each, as they were on the pull request (read with `gh api repos/Preckster/project-sisu/pulls/<n>/commits`).
- **What the check does with it.** A commit without a sign-off is accepted if its full 40-character id is on the list, and for no other reason. A short id, a look-alike commit with the same message, and a commit that lists itself are not accepted. A line in the file that is not a full id, a comment, a blank line or an indented line stops the check with the line named, so that a typing mistake cannot pass quietly. The log marks such a commit `excepted` and says which file.
- **Where it reads the list from.** For a pull request, from `dev`, not from the branch being checked: a pull request that added its own unsigned commit to the list would otherwise excuse itself. A release pull request (into `main`) reads it from `dev` too, because `main` does not have the file until the first release brings it. For a push, it reads the file at the pushed tip, which has been through a pull request already. If the file is not there, the list is empty. The consequence is that a pull request that adds an entry is itself checked without it, which is the point.
- **The list is for these three.** Add to it only if a squash merge has lost its trailers by mistake again, in a pull request of its own that says how it happened, and with the sign-offs of the commits it squashed. Do not use it for anything that can still be fixed in a branch.
- **Tried** (the run block of the workflow, run on the real history; the figures are in the pull request that closed issue #161): the squash `e2be147` alone fails; with the file at the tip of the push it passes; with an unlisted commit without a sign-off on top it fails and names that commit; a short id in the file fails; a commit with the same message and another id fails; a release pull request from a `dev` that has the file passes with the two commits marked `excepted`, and from a `dev` that has not it fails on exactly those two (the figures were taken before the third entry was added); a pull request that lists its own unsigned commit still fails.

**Keeping the sign-offs when a pull request is squashed.** The reviewer who merges a pull request into `dev` merges it with `--squash`, and GitHub then writes the message of the squash from what is given. If only the description is given (`gh pr merge <n> --squash --body "<description>"`), the trailers of the commits are lost, and the push to `dev` fails `Sign-off`. The message must therefore end with the `Signed-off-by` lines of the commits that were squashed. The command is in `CONTRIBUTING.md`, in "Merging a pull request into `dev`": it writes the description and the sorted, distinct `Signed-off-by` lines of all commits of the pull request into a file, and gives the file to `gh pr merge --squash --body-file`. After the merge, read the new commit on `dev` with `git show -s --format=%B origin/dev`: the lines must be there.

**Why not read the co-authors of the squash instead.** It was considered, and not chosen. A sign-off is a statement by the person who made the commit that they may submit it (the Developer Certificate of Origin, in `CONTRIBUTING.md`). A `Co-authored-by` trailer is GitHub's way of crediting a person, it carries no such statement, and GitHub adds it by itself for the authors of the commits, whether or not they signed off, so reading it would let a commit pass whose author never signed anything. It would also give the check two meanings. Keeping the trailers in the squash is a change of one command for the person who merges, and it leaves the message of the commit on `dev` saying who signed what.

**Run it yourself**, in a clone with `origin` fetched, on the branch you are about to push:

```sh
git fetch origin
for c in $(git rev-list HEAD --not origin/dev origin/servo-upstream); do
  git show -s --format=%B "$c" \
    | grep -Eq '^Signed-off-by: .+ <[^<> ]+@[^<> ]+>[[:space:]]*$' \
    && echo "ok       $(git show -s --format='%h  %s' "$c")" \
    || echo "MISSING  $(git show -s --format='%h  %s' "$c")"
done
```

**Fix it** by signing off the commits and pushing again: `git rebase --signoff origin/dev`, then `git push --force-with-lease` to your own branch. (Force-pushing your own pull request branch is fine. It is `dev`, `main` and `servo-upstream` that must never be force-pushed.)

### Clippy

**What it does.** It runs `./mach clippy --locked -- -- --deny warnings`, which is the command Servo's own lint workflow runs for clippy.[1] Clippy is Rust's linter. It compiles the whole workspace in "check" mode (no code is produced, but every dependency is analysed), so it is slow for a lint and quick for a build. Any warning is an error. `./mach clippy` cannot be combined with `--use-crown` (the `mach` command refuses it), which is why the two are separate jobs.

**How the runner is prepared.** As for the Linux build job below, less `crown`, `nextest` and the build itself: `uv`, `cargo-binstall`, then `./mach bootstrap --yes --skip-lints --skip-nextest` for the system packages and the Rust toolchain (with its `clippy` component, named in `rust-toolchain.toml`).

**Run it yourself.** `./mach clippy --locked -- -- --deny warnings`.

**The stand-in on Boa.** `./mach clippy` builds `preck-js` with SpiderMonkey, so it never compiles the stand-in on Boa (`preck/js/src/boa/`, issue #39). A second step runs the same lint on it, with Boa and not SpiderMonkey: `cargo clippy --locked --all-targets -p preck-js -p preck-js-check -p preck-dom-check -p preck-dom-trial --no-default-features --features boa -- --deny warnings` (since issue #148 with `preck-dom-trial`, the trial's checks). It adds the time of compiling Boa and Wasmtime in check mode.

### Linux build and test

**What it does.** In this order, on `ubuntu-24.04` (4 processor cores, 16 GB of memory):

1. **Prepare.** `uv`, `cargo-nextest` and `cargo-binstall` are downloaded at pinned versions and checked against SHA-256 sums. Then `./mach bootstrap --yes --skip-lints --skip-nextest` installs the system packages and the Rust toolchain, which is step 6 of [building.md](building.md) less the lint tools (the `Style` job has those) and `nextest` (which the job installs itself, so that its version and sum are ours). `crown` is installed with `cargo install --path support/crown --locked`.
2. **Build.** `./mach build --use-crown --locked`, with `RUSTFLAGS=-D warnings`. This is the debug build of building.md, step 7, with three additions, all things Servo's own workflows do for their builds: `--locked` (the build fails if `Cargo.lock` would change), `--use-crown` (Servo's own lints for its Rust code, which catch rules about DOM objects and garbage collection that the compiler does not) and `-D warnings` (a compiler warning in our crates is an error; warnings in dependencies from crates.io are not).
3. **Smoke test, Servo's: `xvfb-run ./mach smoketest`.** It starts servoshell on a page that closes itself (`tests/manual/close-on-load.html`) and requires it to exit cleanly, in a virtual display. Takes seconds.
4. **The programs of `preck/` that are built and run**, one line each, in alphabetical order:
   - **Headless smoke test, issue #5: `./mach build -p preck-headless`, then `target/debug/preck-headless smoke`.** It builds the test program in `preck/headless/` and runs it. It loads four pages, a page that cannot be loaded and an isolation check in servoshell, with no display (`docs/headless.md`). It is the place in the workflow that was kept free for #5. Since issue #85 page content runs in content processes by default, so this run also checks that a page really ran in a content process and that none is left behind when the engine stops (issue #54, `docs/design/process-split.md`). A second check kills servoshell instead of stopping it, and requires that no content process it started is still running 5 seconds later (issue #87, gap G10). Then **`target/debug/preck-headless smoke --sandbox`** runs the same test with the test lockdown on (issues #92 and #93, `docs/design/process-lockdown-linux.md`): a content process that opens a file or makes a socket gets an error and the log names it, and every page must still render, which they do because fonts reach a content process through the first process. Then **`target/debug/preck-headless smoke --single-process`** runs the same test with every page in the servoshell process.
   - **The browser window, issue #55:** `./mach build --locked -p preck-shell` builds `preck/shell/`, without `--use-crown`: its engine features differ from servoshell's, so Cargo builds the engine a second time, and crown's lints, which the first build has checked, fail on that second build (`type must be rooted` in `servo-script`). Then `xvfb-run -a target/debug/preck-shell --check --screenshot …` opens the window in a virtual display and runs its self-check: it types an address, goes back, goes forward, reloads, and presses Tab, Shift+Tab and F6 through every control, checking where the keyboard goes (`docs/shell.md`). Two more steps follow (issue #78): `preck-shell --check-start-pages` opens the welcome page, presses Tab three times and Space to reach and press Continue, and fails if the engine is asked to load anything but `about:blank` or reports any other address; then `strace -f -e trace=network` is put round the new tab page, the welcome page and that same run, and any `AF_INET` or `AF_INET6` call fails the step (it installs `strace` first). Together they are the test that opening either page causes no network request.
5. **Script tests: `./mach test-scripts`.** The tests of `mach`'s own Python code (the tidy rules, the try-job parser, the build scripts). Seconds.
6. **Unit tests: `./mach test-unit --nextest-profile ci`**, with `NEXTEST_RETRIES=2` and `LANG=en-US`, as in Servo's workflow. 1,117 tests in 66 test programs, run by `cargo nextest`.
7. **Tests of each crate: the `cargo test` commands of the table [Tests of each crate](#tests-of-each-crate)**, one step each, in the order of the table. `./mach test-unit` covers none of them. The table says what each is and which of them run on Linux only.
8. **Report.** The disk and memory used (see [Runner usage](#runner-usage)).

Every step after the build runs even if an earlier test step failed, as long as the build succeeded, so one failing test step does not hide another.

**Why `NEXTEST_RETRIES=2`.** Servo retries unit tests twice in its workflow, because of a test that fails by chance (Servo's issue 30683). A test that passes at the second try is reported as "flaky", not as a failure, and is still listed in the log. If a flaky test of ours shows up, fix it rather than raising the number.

**Why `CARGO_PROFILE_DEV_DEBUG=line-tables-only`.** The debug profile normally writes the full debugging information. The jobs ask for line tables only, which is enough for a backtrace with file names and line numbers, and no use for a debugger, which nobody attaches to a CI run. The full information made the Windows unit tests take 28 min 15 s, against 10 min 44 s without it, and the Windows build 13 min 25 s and 18 min 9 s (two runs), against 11 min 41 s and 15 min 54 s. On Linux the build went from 10 min 38 s and 11 min 24 s to 9 min 10 s, and the unit tests from 11 min 47 s and 8 min 11 s to 5 min 30 s (see [How long they take](#how-long-they-take)). It is a setting of the runs only: a build on your own machine keeps full debugging information.

**What it does not do.** It does not build in release mode, run the Web Platform Tests, or run any other platform. [What runs on every pull request, and what does not](#what-runs-on-every-pull-request-and-what-does-not) says why.

**Run it yourself.** After the steps of [building.md](building.md) (this is how the job goes about it):

```sh
RUSTFLAGS='-D warnings' ./mach build --use-crown --locked   # crown: cargo install --path support/crown --locked
xvfb-run ./mach smoketest                                   # or without xvfb-run, on a desktop
RUSTFLAGS='-D warnings' ./mach build --use-crown --locked -p preck-headless
target/debug/preck-headless smoke
target/debug/preck-headless smoke --sandbox
target/debug/preck-headless smoke --single-process
./mach test-scripts
./mach test-unit
# then the cargo test command of each row of the table "Tests of each crate" that says Linux
```

#### No new machine code

**What it checks.** The plan ([`design/boa-swap.md`](design/boa-swap.md), section 3) runs JavaScript on Boa and WebAssembly on Wasmtime's interpreter, Pulley, so that a content process never has to create machine code. The test `no_new_machine_code` in `preck/js/tests/no_new_machine_code.rs` makes that a check that fails when it stops being true. It is the probe `design/boa-swap/probe/src/bin/nojit.rs`, kept as a test. In a process that has applied `prctl(PR_SET_MDWE, PR_MDWE_REFUSE_EXEC_GAIN)` it confirms that the kernel accepted the ban and refuses both ways of making machine code (a mapping that is writable and executable, and making written memory executable); that Boa runs JavaScript (a regular expression, typed arrays, JSON and a promise job); that Wasmtime compiles a module to Pulley and interprets it; that JavaScript calls Wasm and Wasm calls back into JavaScript; and that compiling the same module to the machine's own code, with Cranelift, is refused.

**How it is kept away from the other tests.** The ban cannot be lifted, so the test starts its own test program again as a child process and applies the ban there. The test runner is not affected. The child test, `child_checks`, is marked `#[ignore]` and does nothing unless the parent asks for it, so it shows as "ignored" in a run. The parent fails unless the child exits cleanly and prints its closing line, so a child that ran no checks cannot pass by mistake.

**When it is skipped.** On a system that is not Linux, and on a Linux kernel older than 6.3 (the first with `PR_SET_MDWE`), the test passes after printing why to standard error (visible with `-- --nocapture`). The runner of the `Linux build and test` job is `ubuntu-24.04`, which has a kernel newer than 6.3, so the test runs there. The job prints `uname -r` and runs the test with `--nocapture`, so its log shows the kernel and every check, and tells a run from a skip. It is not run on Windows, where it would only skip.

**Run it yourself,** on Linux, from the root of a checkout (this builds Boa and Wasmtime, which a default build does not):

```sh
cargo test -p preck-js --no-default-features --features boa -- --nocapture
```

#### The page census

**What it checks.** What Servo's tree of a page gives to the platform libraries, which is all a screen reader will ever be given of a page (issue #158; the measurement is in [`design/accessibility-page-content.md`](design/accessibility-page-content.md), section 3). The test `census_of_the_accessibility_tree` in `components/servo/tests/accessibility_census.rs` loads a page of ours with one of each kind of content, `docs/design/accessibility-page-content/census/page.html`, with accessibility switched on, collects the tree that Servo sends to its embedder, and does two things with it. It runs in the step `./mach test-unit` of `Linux build and test` (and on Windows, in the unit tests of that job), as one of the tests of the `servo` crate. The file with the test is the only file of this check that is in one of Servo's own directories, and no file of Servo's is changed.

1. **The rule, whatever the expected file says** (the safety rule decided on issue #72). The test fails if the characters of the password on the page (`secret`) appear in any node of the tree, in any property of it, or if the words of the two paragraphs that the page hides (`invisible`, hidden with `visibility: hidden`, and `hidden-aria`, hidden with `aria-hidden`) appear in a node that AccessKit's reader keeps, or in or under a node that offers text. Today the words are in Servo's tree, in text runs that the reader passes over, so the second half holds; it is there to fail on the day Servo or AccessKit starts to offer text to the platform without leaving hidden text out. The test also fails if the page no longer holds the password or the words, so that an edit of the page cannot make the rule empty. Seven more tests in the same file check the check itself, with no engine: five try the rule on small trees made by hand (a password in a name, in a value and in a node the reader passes over; the hidden words in a kept node and under a node that offers text; hidden words in a passed-over run, which is allowed; and a tree that is as it should be), and two try the difference printer.
2. **The tree a platform adapter walks against an expected file**, `docs/design/accessibility-page-content/census/expected-tree.txt`. One line for each node the reader keeps, with its role, the name the platform would be given, its tag and `id`, and what it can do (`focusable`, `invocable`). The test fails when the tree differs, and prints the difference: `-` for a line the file has and the tree has not, `+` for the reverse, with two lines around each change, and then every node as Servo sent it, marked as kept, passed over or left out. The file's own comment lines (those that start with `#`) are not compared. At the time the check was written, the file was equal to the last part of [`results/census-as-it-is.txt`](design/accessibility-page-content/results/census-as-it-is.txt), which was measured at `71d2d19`: Servo had not moved in a way that this tree can see.

**The monthly merges of Servo.** The check runs on the merge pull request like any other. If Servo's accessibility code has changed what a screen reader would be given, the test fails and prints the lines that differ. **The expected file is to be read and updated, not regenerated unread.** Read each changed line and decide what it means for a user (a role gained, a name gained, a name lost, a node gone); then run the test with `CENSUS_UPDATE=1` to write the new lines, read the difference in `git diff`, and say in the description of the merge pull request what changed and whether the statement of what works needs revising ([`design/accessibility-page-content.md`](design/accessibility-page-content.md), section 8). **That statement is in four places, which are changed together and word for word:** section 8 of that document, `README.md`, `docs/shell.md` and `docs/design/accessibility-route.md`; the head of the expected file says so, and the step of the `Style` check that is described under [Style](#style) fails if they differ. If the new tree gives a screen reader a kind of content that the statement says it does not (the words of paragraphs, lists, buttons, form fields), the statement is revised to say so in the same pull request; a claim that pages can be read or filled in is made only when levels 3 or 4 of section 8 hold, which needs a person to have tried it. `CENSUS_UPDATE=1` does not excuse the rule of the first paragraph: a password or a hidden word in the tree fails the test whatever the file says, and that failure is not to be updated away, it is to be understood.

**Run it yourself**, after a build (`./mach build`), on Linux:

```sh
./mach test-unit -p servo -- -E 'binary(accessibility_census)'               # the check
./mach test-unit -p servo -- -E 'binary(accessibility_census)' --no-capture  # and print what it found
CENSUS_UPDATE=1 ./mach test-unit -p servo -- -E 'binary(accessibility_census)'   # write the expected file, then read git diff
CENSUS_OUT=/tmp/census.txt ./mach test-unit -p servo -- -E 'binary(accessibility_census)'   # the whole census to a file
```

The page and the expected file are in `design/accessibility-page-content/census/`, beside the program that measured the page (the record of the measurement in `design/accessibility-page-content.md`). The page is therefore not to be edited without reading the rule above. The first run of the servo tests is a build of the engine with the features the tests need, and takes as long as a full build.

### Windows build and test

**What it does.** The same, on `windows-2022` (Windows Server 2022, 4 processor cores, 16 GB of memory), in PowerShell:

1. **Prepare.** `uv` and `cargo-nextest` are downloaded at pinned versions and checked against SHA-256 sums. The Rust toolchain named in `rust-toolchain.toml` is installed with `rustup toolchain install`. `.\mach fetch` downloads the crates and the Windows build tools Servo keeps (`moztools`), and `.\mach bootstrap-gstreamer` downloads and unpacks GStreamer 1.22.8 from Servo's `servo-build-deps` releases. GStreamer is for the unit tests only: `.\mach test-unit` builds and runs the engine's GStreamer back end. The programs themselves are built without it (step 2), and the download holds none of it. `crown` is installed as on Linux.
2. **Build.** `.\mach build --media-stack dummy --use-crown --locked` with `RUSTFLAGS=-D warnings`, in the debug profile. `--media-stack dummy` (issue #269) builds the engine with its dummy media back end and makes `.\mach build` copy no GStreamer DLL beside the program, so what the download offers is what was tested. Every `.\mach build` of this job has it, because each one runs the copying step.
3. **Smoke test, Servo's: `.\mach smoketest`.**
4. **The programs of `preck/` that are built and run**, one line each, in alphabetical order:
   - **Headless smoke test, issue #5: `.\mach build --media-stack dummy --use-crown --locked -p preck-headless`, then `target\debug\preck-headless.exe smoke`.** `docs/headless.md` says the program has been run on Linux only, so this is also its first run on Windows. Page content runs in content processes by default, and this run is the only place where that mode is tried on Windows. It is also the Windows test of issue #87: a check in it kills `servoshell.exe` and requires that no content process (a `servoshell.exe` started with `--content-process`) it started is still running 5 seconds later; the engine ties them to itself with a job object. Then `target\debug\preck-headless.exe smoke --single-process`, as on Linux. Then `target\debug\preck-headless.exe smoke --sandbox`: the same pages with every content process under the pieces of the Windows lockdown that are turned on (issue #270, [`design/process-lockdown-windows.md`](design/process-lockdown-windows.md#510-what---sandbox-is-since-270); until then it was the test token of issue #91, [decision record 0004](decisions/0004-windows-transport.md)): at low integrity, where it cannot open servoshell, in a job of its own, and under the mitigation policies that today's engine runs under. Every channel and every piece of shared memory that a page needs then reaches its content process through servoshell, so the pages passing is the test of the transport; one more check in that run asks Windows from outside for the integrity levels of servoshell and of its content processes and for the mitigation policies of each content process, and requires the content processes to be at low integrity and below servoshell, with every policy on that a piece turns on. A second step runs the same command as a user who is no administrator, whom the step makes for the run (in the group Users and no other, with a random password that stays in the step): the runner's own user is the built-in administrator, whose programs run at high integrity, which a person's browser does not. That step fails if the test fails, if it has not ended after ten minutes, or if its output does not hold the lines that say that the user is at medium integrity and that the smoke test and its check of the lockdown passed. (On Linux `smoke --sandbox` is not run by the checks: see [headless.md](headless.md#with-the-test-lockdown).)
   - **The media probe, issue #269: `etc\ci\check-media-probe.ps1`.** It loads `docs/media-probe/media-probe.html` with `preck-headless load`, and compares what the page prints with `docs/media-probe/media-probe.expected.txt`: `MediaSource`, `MediaKeySystemAccess`, `VideoDecoder` and `RTCPeerConnection` are not defined, `AudioContext` is, and `canPlayType` answers `""` for each of sixteen types. A build with GStreamer answers `"probably"` or `"maybe"` for most of them, so this step fails if the programs were built with it. It is the probe of [licences-native.md](licences-native.md#41-what-the-browser-has-with-gstreamer-and-what-it-loses-without-it), kept as a test. The same script runs again on the collected copy of the download.
   - **The browser window, issue #55:** `.\mach build --media-stack dummy --locked -p preck-shell`, then `target\debug\preck-shell.exe --check --screenshot …`, as on Linux but with the display of the runner and not a virtual one (`docs/shell.md`). A second step runs `target\debug\preck-shell.exe --check-start-pages` (issue #78: opening the window's own pages asks the engine for nothing).
   - **The window's tree, issue #120:** the browser window is started and read through UI Automation, and its controls are compared with a file in the repository ([below](#the-windows-tree-of-the-browser-window)).
5. **Unit tests: `.\mach test-unit --nextest-profile ci`**, with `NEXTEST_RETRIES=3` (Servo's figure for Windows). Then the `cargo test` commands of the table [Tests of each crate](#tests-of-each-crate) that run on Windows, one step each, in the order of the table.
6. **The download, for a push to `dev` only** ([below](#the-windows-download)): the programs are collected, run once from the collected copy, and uploaded.
7. **Report.** The disk and memory used.

There is no `mach test-scripts` step: it tests `mach`'s Python code, which is the same on both systems, and the Linux job runs it.

**Why `.\mach bootstrap` is not run.** On Windows it installs CMake, LLVM, Ninja and the WiX tools with `winget`, and the runner has no `winget`. It does not need it: the image has CMake 3.31, Ninja 1.13 and LLVM 20.1 (the version Servo's workflows use), and the Visual Studio 2022 build tools that the build found and used (the build succeeded with them). WiX makes the installer (`.\mach package`), which the jobs do not run. The job installs the two things that `bootstrap` would have installed beyond these: the Rust toolchain, and GStreamer (which the unit tests need, and the programs do not). Reading `python/servo/platform/windows.py` shows these are the only two, and `.\mach bootstrap-gstreamer` is the part of `bootstrap` that does the second. The job prints the versions of CMake, Ninja and Clang, so that a change of the runner image shows in the log.

**Building with GStreamer, to test media on your own machine (issue #269).** The Windows job builds none of the programs with it, and no download carries it. (The Linux job builds `servoshell` with it, as `./mach build` does by default: no Linux build is published, and it keeps the GStreamer back end compiled and tested.) To try audio and video locally, build `servoshell` as `./mach build` (GStreamer is its default) and the window as `./mach build -p preck-shell --features media-gstreamer`; on Windows run `.\mach bootstrap-gstreamer` first. [building.md](building.md#building-with-gstreamer) has the steps, and the probe page that shows which build you have. The unit tests are the one place where the checks do use GStreamer: `mach test-unit` builds and runs the engine's GStreamer back end, on Linux and on Windows.

**Where the files are.** The code is checked out on the `D:` drive, which has 236 GB free at the start; `C:` has 82 GB. The build output goes next to the code, under `target\`, so on `D:`. Servo's own workflow moves it to `C:` when the checkout lands on `D:`, because it also copies `resources` there; ours does not need that.

**Run it yourself.** On Windows 10 or 11, with the Visual Studio components, `uv` and `rustup` of [building.md](building.md#windows):

```powershell
.\mach bootstrap
$env:RUSTFLAGS = '-D warnings'
.\mach build --use-crown --locked
.\mach smoketest
.\mach test-unit
```

### The Windows tree of the browser window

**What it is (issue #120).** A screen reader on Windows (NVDA, Narrator) does not look at the window. It asks Windows' UI Automation for a tree of controls, each with a name and a type, and reads that. The browser window describes itself with AccessKit ([shell.md](shell.md), issue #116), so a change that loses a control's name or type would leave the window looking the same and make it unusable to a person who cannot see it, and no test of the picture would notice. This step is the one that would. It is piece 6 of section 5.3 of [`design/accessibility-route.md`](design/accessibility-route.md), and the step that its trial ran once on a throwaway branch.

**What the step does.** It is the step "Read the window through UI Automation (uia-dump)", after the self-check of the window and before the unit tests, and it runs on every pull request, as the job does.

1. It builds `uia-dump` (`cargo build --locked -p preck-uia-check`; the crate is `preck/uia-check`), a UI Automation client of the kind a screen reader is.
2. It starts `target\debug\preck-shell.exe` with the address `about:blank` (with no address the window opens on the new tab page, issue #78, named "New tab - Preck" and with Reload greyed, so the press of Reload in point 4 would have nothing to press), and waits up to 120 seconds for a window with a name.
3. `uia-dump` prints the whole tree (`dump`), so that the log shows what a screen reader was given. Then `check-tree preck\shell\uia-expected-tree.txt` compares the window's controls with the file. The file lists **names and types**, one control to a line, two spaces for each level of nesting, and **no position or size**, so that a different screen or a different size of window changes nothing. A text field may also have `value="…"` after its name, and then the comparison checks what the field holds (since issue #118: the address field holds `about:blank` as the window opens); a control with no `value` in the file may hold anything. The elements that Windows adds to every window itself (the title bar, the system menu and three buttons) are left out: they are the elements that name no UI framework, and the file does not list them. The comparison is of the type and the name, in the order a screen reader meets them. A tree that is not yet complete is read again for up to ten seconds before it is judged, so a window that is slow to hand over its tree does not fail; a tree that is wrong takes ten seconds longer to fail.
4. It then looks for the three words of the census rule (below) with `forbid`, asks where the keyboard is and moves it (issue #117, below), presses Reload through UI Automation (`invoke`, which fails if the window does not answer) and compares the tree again, so that a press does not break it. Last, it works on the address field as a screen reader does (issue #118, below): it puts in a text, selects parts of it and puts the caret in it, and asks after each what the field says.
5. It ends `preck-shell.exe` and everything it started (`taskkill /T /F`), **whatever happened**, and fails if a `preck-shell` or `servoshell` process is still there afterwards. The unit tests that follow therefore find nothing running and nothing holding `target\debug\preck-shell.exe`.

There is no `continue-on-error`, and the step has a `timeout-minutes` of 10. Since issue #119 the window is started twice, once on `about:blank` (points 2 to 5 above) and once on the census page, and the page's own tree is in the window's tree: see "The page in the window's tree" below.

**The time it adds.** On the pull request that added it (run 48690976561, commit `dfc435c`) the step took **21 seconds**, of which the build of `uia-dump` was 9 s (the `windows` crate and the new crate; everything else was already built), and the unit tests of `preck-uia-check` took 2 s: **23 seconds on a job of 41 min 30 s**, about 1%. It is longer only when the tree is wrong: the comparison then looks again for ten seconds, and the step does it twice (before and after the press), so the step took 34 s in the failing run below.

**Tried (issue #120).** On a throwaway pull request (#211, closed, branch deleted) whose only change was the empty name of the address field (`strings::ADDRESS`), run 48690982309 failed in this step and named the control; the unit tests that follow it still ran, and nothing was left running (job 149665981501, https://github.com/Preckster/project-sisu/actions/runs/48690982309/job/149665981501). The same code with the name in place passed (run 48690976561). The self-check of the window and the tests of `preck-shell` failed on the throwaway branch too, as they should; this step is what shows a screen reader's side of it, with the control, its place and what to do.

**What a failure says.** Which control, where it stands, what was expected and what was there, and how it differs. This is the line of the failing run:

```text
uia-dump: FAIL check-tree preck\shell\uia-expected-tree.txt: 1 difference(s) from the expected tree
uia-dump:   Window "Preck" > ToolBar "Navigation": expected Edit "Address", found Edit "" (the control has lost its name)
```

The other sentences are `… (the control's type has changed)`, `… (the control's name has changed)`, `… is missing (it is in the expected tree and not in the window)`, `… is new (it is not in the expected tree)` and `… the controls are in another order`. The step then ends with the instruction that follows.

**If the change is meant.** Change `preck/shell/uia-expected-tree.txt` in the same pull request, and say in the description why a screen reader's view of the window changes. That is the only edit needed. The file is read by no other check. The same names and types are the table "What the tree holds" in [shell.md](shell.md#what-a-screen-reader-is-given).

**Where the keyboard is (issue #117).** `expect-focused TYPE NAME` fails unless the element that UI Automation says has the keyboard has that type and that name. It asks again for up to three seconds before it judges, because the window moves the keyboard on its own thread after UI Automation asks. The step runs it on the window as it opens (the page, the group `Page`: a window opens with the keyboard on the page; since issue #119, when an assistive tool asks, the page's own tree is in the window's and the keyboard on the page is on an element of it, which `expect-focused-in Page` asks, see below), then gives the keyboard to Reload, the address bar, the tab and the page in turn with `focus` (UI Automation's `SetFocus`, which AccessKit hands to the window as the action `Focus`) and asks after each move. The lines below are those of the trial of issue #117, when the page was a picture named `Page` (it is a group since issue #119). The dump that the step prints shows `HAS-KEYBOARD` on the element that has it. If the tree says the keyboard is somewhere other than where the window put it, the step fails with a line like `uia-dump: FAIL expect-focused Button "Reload": the keyboard is on Image "Page"`. Real key presses are not in this step: they depend on which window the runner's desktop has in front. They were tried once, on a throwaway branch ([shell.md](shell.md#the-dump-from-the-windows-runner)), and moved the keyboard as the unit tests say; the keys are tested by `cargo test -p preck-shell --no-default-features` and by the self-check of the window, which presses Tab, Shift+Tab and F6 through the live window.

*The time it adds.* In the run of the pull request that added it (run 48710545800, commit `8e34fdb`) the five questions took 0.11 seconds, and the whole step 18 seconds. *Tried.* On a throwaway branch (`trial/117-focus-fails`, run 48710673404) whose only change was that the tree always says the page has the keyboard, the step failed in the three places where it is not so, and named each, and the checks of names and types and the press of Reload still passed:

```text
uia-dump: PASS expect-focused Image "Page": the keyboard is on it
uia-dump: focus "Reload": done
uia-dump: FAIL expect-focused Button "Reload": the keyboard is on Image "Page"
uia-dump: focus "Address": done
uia-dump: FAIL expect-focused Edit "Address": the keyboard is on Image "Page"
uia-dump: focus "New tab": done
uia-dump: FAIL expect-focused TabItem "New tab": the keyboard is on Image "Page"
uia-dump: focus "Page": done
uia-dump: PASS expect-focused Image "Page": the keyboard is on it
```

A failure of a `expect-focused` line means that the tree and the window disagree about where the keyboard is: look at `preck/shell/src/access.rs` (`node_of`) and `preck/shell/src/focus.rs`, not at `uia-expected-tree.txt`, which says nothing about the keyboard.

**The address field (issue #118).** After the second comparison of the tree, the step does to the address field what a screen reader does, through UI Automation, and asks after each move what the field says. Three commands read the field, and each asks again for up to three seconds before it fails, because the window answers a request on its own thread: `expect-value NAME VALUE` (the Value pattern and the Text pattern both hold exactly VALUE), `expect-caret NAME N` (the caret is after the Nth character and nothing is selected) and `expect-selection NAME START END` (the characters from START up to END are selected). Characters are counted from the start of the text, as UI Automation counts them. The step runs, in this order: `set-value Address 'https://example.org/set-from-outside'` and the value and the caret at its end (after character 36), `select-text` of characters 8 to 15 (`example`) and the same selection read back, and the keyboard on the address field, a caret after character 20, all 36 characters selected, then `set-value Address 'about:blank'` and the caret after character 11, and a last `dump`, which shows the field's value, caret and selection as a screen reader is given them. A failure prints what the field said (`uia-dump: FAIL expect-caret "Address" 20: wanted the caret is after character 20, with nothing selected; it says value "…", text "…", the caret after character 36`): look at `preck/shell/src/access.rs` (`State::caret`, `text_position`), `watch.rs` and `App::access_action` in `app.rs`, not at `uia-expected-tree.txt`, which has only the value the field starts with. The same requests are made to the window by its self-check on Linux ([the self-check](shell.md#the-self-check-and-the-screenshot)), which is where a failure is found first.

**The page in the window's tree (issue #119).** Piece 5 of section 5.3 of the route document: the engine's own tree of the page hangs inside the window's, below the group named `Page`, so that an assistive tool finds the page's headings and links inside the window. Two things about it are checked, and a third is shown.

- *The tree is built only when a tool asks.* The window starts the engine with its preference `accessibility_enabled` off. The engine's tree of the page is built only after UI Automation has first asked for the window's tree (AccessKit's adapter says so to the window, `preck/shell/src/bridge.rs`), and then the window switches the preference on and asks the engine for the page's tree (`Engine::start_page_tree`). Until then the engine sends no tree at all, which the self-check of the window shows on every system with `preck-shell --check`: it counts the trees the engine has sent, finds none (`ok: no assistive tool had asked, and the engine had built no tree of the page (0 updates)`), has an assistive tool ask in the way the adapter does, and finds the page's tree in the window's (`ok: an assistive tool asked, and the engine built the page's tree: …`). The self-check reads the window's tree and the page's with AccessKit's own reader (`preck/shell/src/page_tree.rs`), the library the Windows adapter is built on, so that it can find the headings and the links where only Windows has an adapter. It then asks, as an assistive tool does, for the keyboard to be put on the link of the test page and for the link to be pressed, and finds that the window says the page has the keyboard, that the reader's focus is the link, and that the address changed.
- *The Windows step finds the page.* On the census page (`docs/design/accessibility-page-content/census/page.html`), `uia-dump` finds the headings `Census heading one` and `Form fields` (`expect-heading`) and the link `Skip to the text` (`expect`). Then it asks, through UI Automation, for the keyboard to be put on the link (`focus`) and finds that the element with the keyboard is that link (`expect-focused Hyperlink`) and is below the window's `Page` group, which is an element of the page and not the window (`expect-focused-in`); and it presses the link (`invoke`) and finds that the address field now ends with `#text` (`expect-value-ends`): the press reached the engine. The same census page is read on `about:blank` in the other run of the step, where the keyboard given to the page must be on an element of the page too. A failure of `expect-heading` or `expect` names the missing element and means that the page's tree did not reach UI Automation: look at `preck/shell/src/bridge.rs` (`publish_page`) and `preck/shell/src/app.rs` (`forward_page_updates`).
- *What is below `Page` is not compared with a file.* `check-tree` stops at the group `Page` (`uia-expected-tree.txt` says `Group "Page"` and nothing under it), because what is below it is Servo's, and a change that Servo makes to what a page offers is the business of the page census check of issue #158, not of a check of the window.

**The census rule (issue #72), on what the window shows (issue #119).** The rule is that no password character and no hidden text may be in the accessibility tree. Since the page's tree is joined to the window's, the rule applies to what a screen reader is given by the window as it does to the engine's tree, which the page census check of issue #158 does on Linux (`docs/checks.md`, "The page census"). `uia-dump forbid TEXT` fails if the name, help text, value or text of **any** element of the window, Windows' own elements included, holds TEXT, and says where, without repeating the text. The step runs it on the census page for `secret` (the password the page holds) and for `Words that are not visible` and `Words hidden from assistive tools` (the words of its two hidden paragraphs), before and after the press. The self-check of the window runs the same rule on every system, on the second test page (`preck/shell/tests/pages/two.html`, with the words `secret`, `invisible` and `hidden-aria`): `preck/shell/src/page_tree.rs` looks in every node of the window's tree and the page's: the check fails on the password in any node, and on the hidden words in a node that AccessKit's reader keeps or that offers text, as the census check does (the words may be in a text run that the reader passes over, where Servo leaves them, and no platform is given those). Today **no word of any page reaches UI Automation**, because the engine's tree holds no text that the platform library offers (`design/accessibility-page-content.md`, section 4.1), so the `forbid` lines can only pass; they are there to fail on the day text arrives without the hidden text left out. What this still does not say is that a page can be read: it cannot, only its headings, links and regions are offered, and nothing in the repository should say more.


**Where the client comes from.** `preck/uia-check/src/main.rs` is the client of the route's trial (`docs/design/accessibility-route/probe/src/bin/uia-dump.rs`, which stays as the trial left it, as evidence) with the commands of issues #117, #118 and #119 added (`expect-focused`; `expect-value`, `expect-caret` and `expect-selection`; `expect-focused-in` and `expect-value-ends`; `expect` and `expect-heading` ask again for ten seconds, because the page's tree arrives after the page has loaded). The comparison itself (`src/lib.rs`) needs no Windows and has its own tests (row `cargo test -p preck-uia-check` in [Tests of each crate](#tests-of-each-crate)). The `windows` crate it uses is in `Cargo.lock`, so `cargo-deny` sees it.

**What it does not show.** It shows what UI Automation is offered, not what NVDA or Narrator say; nobody has listened to one yet ([`design/accessibility-route.md`](design/accessibility-route.md), section 8). It checks the window as it opens, not after the person has opened a second tab or reached an error, and it sets the address field's text and caret through UI Automation, not with real key presses (the keys that move the caret are Iced's own field's, and the window reads the caret back from it after each key, which was tried with a real keyboard on Linux). And a runner has no screen reader: a screen reader that reads the tree differently from the client is not caught.

**Run it yourself**, on Windows, after `.\mach build --locked -p preck-shell`:

```powershell
cargo build --locked -p preck-uia-check
$shell = Start-Process target\debug\preck-shell.exe -PassThru
target\debug\uia-dump.exe --pid $shell.Id dump check-tree preck\shell\uia-expected-tree.txt
Stop-Process -Id $shell.Id
```

The comparison's own tests run anywhere: `cargo test -p preck-uia-check`.

### The Windows download

**What it is (issue #122).** For a push to `dev`, `Windows build and test` keeps the two programs it has just built as an artefact that a person can download without a development set-up: how to get it and how to run it is in [shell.md](shell.md#download-a-windows-build). This section is the rules it keeps and what was measured. Every library in the download, with its version and licence, is listed in [licences-native.md](licences-native.md).

**When.** The job has `PUBLISH: ${{ github.event_name == 'push' && github.ref == 'refs/heads/dev' }}`, and the steps that make the download carry `if: ${{ success() && env.PUBLISH == 'true' }}`. So it is made only for a push to `dev`, never for a pull request (a pull request runs the same job, and those steps show as skipped), never for `main` (a release is a pull request into `main`, and the push to `main` that follows is the same code that `dev` already uploaded), and never for `servo-upstream`, which no trigger names. `success()` means that every step before them passed: the build, Servo's smoke test, the headless tests, the self-check of the window and every unit test. What is offered is what was tested.

**What the steps do.** (Four numbered steps; the second has two parts, the programs and the media probe, which are two steps of the job.)

1. **Collect.** (Since issue #234 the step calls `etc/ci/collect-windows-build.ps1`, which the release build runs as well, so that both downloads keep the rules below; the step only adds `README.txt`.) `preck-shell.exe` and `servoshell.exe` from `target\debug`, every `*.dll` beside them (`.\mach build --media-stack dummy` put ANGLE and the Visual C++ runtime there, and no GStreamer: five DLLs in all), the repository's `resources`, and the engine's own resources as `resources\named_resources` (the layout `.\mach package` makes), and a `README.txt` that names the commit and the run. It also puts in what the licences require of a published copy (see "Licences in the download" below). No `.pdb` files, no `.rlib` or other build output, no source and no test data, and nothing from `.git` (the checkout does not keep the token). The step prints the 15 biggest files and the total. **It lists every DLL, and fails if anything of GStreamer is in the download** (issue #269, next section).
2. **Run from the collected copy.** `servoshell.exe -f <close-on-load.html as a file: address>` (Servo's smoke-test page, which closes itself) must exit with code 0, and `preck-shell.exe --check` must pass. Both run from the copy, in another directory, with a `PATH` of Windows' own folders only (so GStreamer's folder is not on it, and a program that was built with GStreamer would not start). A file that the copy lacks fails the check there, not on a tester's machine. The address has to be a `file:` address: servoshell reads `D:\a\...` as an address whose scheme is `d`, loads nothing, and the first trial run waited 120 seconds for a window that never closed. Then **the media probe** (`etc\ci\check-media-probe.ps1`, the same one as above) runs with the servoshell of the copy and the same `PATH`: the answers must be those of a build without GStreamer.
3. **Upload.** `actions/upload-artifact`, pinned to the commit `cf430e030ddbb5b0abf93d22962f4752f3646cd9` (`v7.0.2`), with `name: windows-test-build-<full commit id>`, `retention-days: 30` and `if-no-files-found: error`. It uses the runner's own upload token, not the repository's token, so `permissions: contents: read` stays as it is.
4. **Say where it is.** The link to the artefact goes into the job's summary.

**The rules of this page, one by one.** `contents: read` and no other permission: unchanged. No secret: none is used, and the repository has none. No `pull_request_target`, `workflow_run` or other trigger: unchanged (the triggers are `pull_request` and `push` to `main` and `dev`). One action added, pinned by full commit, from GitHub's own `actions` organisation. Nothing is downloaded from an earlier run, so a pull request cannot put anything where `main` or `dev` would pick it up.

**Licences in the download.** The programs are under the Mozilla Public Licence 2.0, and the DLLs next to them are other people's libraries: ANGLE's two and Microsoft's three (the Visual C++ runtime). Until issue #269 GStreamer's 86 DLLs travelled with them, under the GNU Lesser General Public Licence; the download is now built without GStreamer, as decided on issue #191 ([licences-native.md](licences-native.md#4-gstreamer-the-decision)). Handing a person a copy of these carries duties, so the Collect step puts in:

- `LICENSE`, the repository's Mozilla Public Licence 2.0, at the top of the folder;
- `SOURCE.txt`: the repository, the full commit id that was built, the address of that commit's source (`https://github.com/Preckster/project-sisu/tree/<commit>`, and the same as a zip), and a line that says the programs are built without GStreamer;
- a folder `licences`, with the licence text of each library and an `index.txt` that says which DLLs each text covers, what the library is and where its source is. The texts and the index are kept in the repository, in `docs/third-party-licences/windows-build` (ANGLE's text and the index; two lines in it); only `Microsoft-VC-Redist.txt` (the note that Visual Studio ships for the Visual C++ runtime) is taken from the runner.

The step then **fails**, and nothing is uploaded, if `LICENSE`, `SOURCE.txt` or the index is missing, if the index names a text that is missing or empty, or if any `*.dll` in the folder matches no line of the index (a new library cannot arrive without its licence). Each line of the index has the DLL names it covers (`*` stands for any text), the licence files, a description and a source address, separated by ` | `.

**No GStreamer in the download (issue #269).** The step also prints every DLL with its size and fails if: a DLL, or any other file at the top of the folder or in `licences`, has a name of GStreamer's (`gst*`) or of a library that comes only with it (FFmpeg's `avcodec-*` and the others, `swresample-*`, GLib's four DLLs, `intl-*`, `nice-*`, OpenSSL's two, `orc-*`); a folder named `gst*` is anywhere in it; or a program's import table (read with `llvm-objdump -p`, as the OpenProcess check above does) names such a DLL, which is what a program built *with* GStreamer does even when its DLLs were left out. The last of these is the one that catches a build made without the flag. Because every DLL must also have a line in the index, and the index has lines for ANGLE and Microsoft's runtime only, a new DLL of any kind fails the step, GStreamer's or not.

What this does not settle: the licence text of ANGLE was taken from the upstream project; a project's notice may name a different year or version from the DLL's. Whether Microsoft's terms for the Visual C++ runtime need more than the note that Visual Studio ships, and the licences of the crates that are built into the two programs, are not covered here. It covers this download only.

**Retention and who can read it.** 30 days, then GitHub deletes it; a newer merge makes a newer one. The repository is public, and GitHub lets any signed-in GitHub user download an artefact of a public repository (no one else). It holds what the public source builds and nothing else, so nothing in it is private.

**Size, before issue #269 (with GStreamer; the figures for the download without it are at the end of this section).** In the trial run with the licence files (below): **223,353,720 bytes (213 MiB)** to download, and 699,941,136 bytes (667 MiB, 147 files) once unpacked (the first trial, before the licence files: 223,196,299 and 699,435,763 bytes, 123 files; the 24 files added are the licence texts, the index, `LICENSE` and `SOURCE.txt`, about 0.14 MB). The two programs are 267,181,056 and 242,487,296 bytes: each holds the whole engine, and these are debug builds with line tables. Most of the rest is GStreamer (`avcodec-59.dll` 97 MB, `avformat-59.dll` 34 MB). A release build was tried once and took 23 min 44 s to build on Windows ([What runs on every pull request](#what-runs-on-every-pull-request-and-what-does-not)); its programs have not been measured, and offering one is a separate decision. Each push to `dev` makes one: keep an eye on the size.

**Tried, and what cannot be tried before the merge.** A push to `dev` cannot be tried before the pull request is merged. On the branch of the pull request, a temporary line (the branch's name added to `push: branches` and to the test for `PUBLISH`, removed again before review) made the same job run for a push to that branch. Two runs: the first (run 48618773753, commit `a3ec2ba`) failed at step 2 as described, after 120 seconds, and uploaded nothing, which also showed that a failing step stops the upload; the second (run 48628292808, commit `b3b6609`) passed everything, both programs ended with exit code 0, and the artefact above was uploaded: https://github.com/Preckster/project-sisu/actions/runs/48628292808/artifacts/16449467701. It was downloaded with `gh api repos/Preckster/project-sisu/actions/artifacts/16449467701/zip` and read with `unzip -l`: 123 files, no `.pdb`, and the sizes above. A second trial, for the licence files, the same way (run 48647563265, commit `e780d3d`, which differs from the pull request only by the two temporary lines): the licence step printed `Licence check passed: 91 DLLs, each covered by a line of licences\index.txt; GStreamer 1.22.8`, both programs ended with exit code 0, and the artefact https://github.com/Preckster/project-sisu/actions/runs/48647563265/artifacts/16459188179 was uploaded (read with `unzip -l`: 147 files, 91 DLLs, no `.pdb`, `LICENSE`, `SOURCE.txt` with that commit, and 22 files in `licences`). Before that, the licence step was run alone on a stage of empty files named like the 91 DLLs (it passed) and with a DLL that has no line in the index (it failed, naming the DLL). What this does not show: the run for an actual push to `dev` (the condition `github.ref == 'refs/heads/dev'`), a start of the programs on a real Windows desktop, and SmartScreen.

**Without GStreamer, and how it was tried (issue #269).** As with the first trial, the change was run for a push to a branch of the pull request, which differed from the final tree by two temporary lines (the branch added to `push:` and to the test for `PUBLISH`), and the run for a push to `dev` itself is the one thing that cannot be tried before the merge. Run 48890847534 (commit `5ac7e6c`, 11 December 2026, 36 min 31 s in all) passed every step, among them the build of the three programs with `--media-stack dummy` (servoshell 11 min 19 s, the headless program 11 s, the window 5 min 21 s; each build printed `Not copying GStreamer DLLs`), the check of the import table of `servoshell.exe` (40 libraries, no import of `OpenProcess`; the list of libraries beside it that import `OpenProcess` is **empty**, where `gio-2.0-0.dll` and `libwinpthread-1.dll` were in it with GStreamer), the media probe on the program that was built, 1,139 unit tests (one skipped), and the collection: `DLLs in the download (5)`, `preck-shell.exe imports 39 libraries, none of them GStreamer's`, `servoshell.exe imports 40 libraries, none of them GStreamer's`, `Licence check passed: 5 DLLs, each covered by a line of licences\index.txt; no GStreamer`, 41 files and 508.8 MiB before compression. Both programs ran from the collected copy with a `PATH` of Windows' own folders, and the media probe, run again with the servoshell of the copy, printed what the expected file says. The artefact (`windows-test-build-5ac7e6c0…`) is **165,582,712 bytes (157.9 MiB)** to download, where the one with GStreamer was 223,353,720, and 42 files once unpacked (and not 147): the five DLLs, `LICENSE`, `README.txt`, `SOURCE.txt`, the two programs, `resources`, and `licences\` with `ANGLE-LICENSE.txt`, `index.txt` and `Microsoft-VC-Redist.txt`. The release zip of the release workflow, tried the same way (run 48890847492, 19 min 34 s for the build in release mode): **60,065,487 bytes (57.3 MiB)**, where the one of `v0.2.0-rc.1` is 118,252,116, with 41 files and the same five DLLs; its checksum matched, and `preck-shell.exe --check` from the unzipped copy finished with exit code 0.

The collecting script was also run alone on a stage of a real program and empty files named like our five DLLs (run 48894996108): it passed; it failed, naming the file, with `gstapp-1.0-0.dll`, with `avcodec-59.dll`, with `glib-2.0-0.dll`, and with a folder `gstreamer-1.0` in the resources; and, with the list of names made to hold `kernel32.dll`, which the program imports, it failed with `preck-shell.exe imports KERNEL32.dll, so it was built with GStreamer`. That last is the test of the import check, which a build made without the flag would trigger.

### Releases

**What it is (issue #234).** Every published release carries a compiled build that a person can download and run, and not only the source. For now that is one zip of the browser window for Windows, with a SHA-256 file beside it. The workflow is `.github/workflows/release-build.yml`; it is not one of the six checks above and no branch rule waits for it. An installer, code signing and automatic updates are not part of it (the owner decided on 11 December 2026 that a zip is enough for now; the installer is a later issue).

**What the workflow does not check (issue #192).** The workflow makes the zip and checks that it starts and that every DLL in it has its licence text. What else a release that publishes a build has to carry and to say is a list for a person, in [releasing.md](releasing.md): the tag and the source, the licence page, the terms of use and the privacy notice, the blocker's lists once there are any, and what the release note may say. Each step there names the command or the file that shows it is done, or, for the lists, the test that will.

**When.** On `release: published`, and by hand (`workflow_dispatch`) with the tag as the one input. A draft release starts nothing until it is published. For a release event GitHub reads the workflow file from the tagged commit, so a release gets its build only if its tag already holds this file; a run by hand uses the file of the branch it is started from (`dev`) and builds whatever tag it is given.

**What it does**, in this order, and it attaches nothing unless every step before the last has passed:

1. **Read the tag.** The tag is checked against the form `v1.2.3` (or `v1.2.3-rc.1`) and must have a release (`gh release view`); a mistyped tag fails in seconds. It reaches the steps as an environment variable and is never written into a command.
2. **Check out the tag**, with `persist-credentials: false`, and check that it holds the browser window (`preck/shell`), `etc/ci/collect-windows-build.ps1` and the licence texts, and that `preck/shell/Cargo.toml` has the feature `media-gstreamer` (issue #269). A tag from before them (such as `v0.1.0`, cut before the window existed, or `v0.2.0-rc.1`, which was built with GStreamer) fails here with a message that says so; no zip can be made from it.
3. **Prepare and build**, as `Windows build and test` does ([above](#windows-build-and-test)): `uv` at the same pinned version and sum, the Rust toolchain of `rust-toolchain.toml`, `.\mach fetch` with the same retries (and no `.\mach bootstrap-gstreamer`: nothing of GStreamer is fetched), then `.\mach build --release --media-stack dummy --locked -p preck-shell` (issue #269). Only the browser window is built, in release mode, without crown and without `-D warnings` (the tag has passed both in its own checks). `mach` looks for `target\release\servoshell.exe` after any build, to put the DLLs next to it, and stops if it is missing (the first trial run built for 27 min 42 s and then failed there); the engine's own shell is not built here, so an empty file of that name is made before the build, and the script that collects the files does not take it.
4. **Collect** with `etc/ci/collect-windows-build.ps1`, the script that the Windows download of issue #122 uses too ([The Windows download](#the-windows-download)): `preck-shell.exe` from `target\release`, the DLLs beside it, `resources`, `LICENSE`, `SOURCE.txt` (the full commit and the tag, and where the source is), the folder `licences`, and the same licence check, which fails the run if a DLL has no licence line or anything of GStreamer is in the folder. The workflow adds a `README.txt`.
5. **Zip** the folder as `shell-<version>-windows-x64.zip` and write `shell-<version>-windows-x64.zip.sha256` in the format of `sha256sum` (`<64 hex digits>  <file name>`; check it on Windows with `Get-FileHash -Algorithm SHA256` and compare, or with `sha256sum -c`). `<version>` is the tag without its `v`. The names hold the kind of file, the version and the system, and no product name. A zip of 2 GiB or more fails the step, because GitHub accepts no larger asset.
6. **Unzip and start it.** The zip is unpacked into a new folder on the runner, the checksum file is compared with the zip, the zip must hold `preck-shell.exe`, `README.txt`, `LICENSE`, `SOURCE.txt`, `licences\index.txt` and `resources`, no file in it may be named for GStreamer (`gst*`) or FFmpeg (`avcodec-*`), and `preck-shell.exe --check` is run from the unzipped copy with a `PATH` of Windows' own folders only. It must finish with exit code 0 in 120 seconds.
7. **Attach** with `gh release upload <tag> <zip> <checksum> --clobber`, then read the release back and require both files to be listed as uploaded with the sizes that were made. `--clobber` replaces a file of the same name, so a second run for the same tag leaves one zip and one checksum from one run.

**The rules of this workflow.** `permissions: contents: write` at the top, the one permission the upload needs, and nothing else: not `id-token`, not `actions`, not `pull-requests`. The token is the run's own (`github.token`) and is set as `GH_TOKEN` in the `env:` of the two steps that run `gh` (the check of the tag's release and the upload) and of no other step, so the steps that run `.\mach` and the crates' build scripts do not have it; there is no other secret. No third-party action: `actions/checkout` is pinned to the commit `3d3c42e5aac5ba805825da76410c181273ba90b1` (`v7.0.1`), as in the other workflows, and everything else is a plain PowerShell step with the `gh` that the runner image has. `runs-on: windows-2022`, `timeout-minutes: 150`, and a concurrency group per tag with `cancel-in-progress: false`, so two runs for one tag wait for each other and none is cancelled half way. Nothing is cached.

**Names.** Nothing in the asset names, the workflow or this section carries the working codename or a product name. The program inside the zip is `preck-shell.exe`, which is the crate's name and not a product name, and `SOURCE.txt` names the repository's address, which the licences require (the script builds it from `GITHUB_REPOSITORY`, so the workflow does not spell it). Nothing in the zip names a host, a runner or a person: it holds the commit, the tag and the number of the run.

**What is not in the zip.** `servoshell.exe` (the engine's own test shell is in the test download only), the Linux build, the installer, and a signature. The programs are unsigned, and the `README.txt` in the zip says what SmartScreen will show ([shell.md](shell.md#download-a-windows-build)).

**A Linux `.tar.gz` was not added.** It does not cost little: it is a second release build (a release build took 14 min 49 s on Linux, [building.md](building.md)), and what a Linux archive has to carry has not been worked out: which libraries of the system it may rely on and which it must bring, and which licence texts go with them. Nothing in `docs/third-party-licences` covers Linux. It is a separate piece of work.

**If something fails.** The release stays as it is, with no file attached, and the run is red in [the runs of the workflow](https://github.com/Preckster/project-sisu/actions/workflows/release-build.yml). Read the step that failed. A failure of a download (`mach fetch`) is usually GitHub's storage having a bad minute: open the run and choose **Re-run failed jobs**. A failure of the upload leaves the files on the runner only, and the runner is thrown away, so run the workflow again for the same tag, from `dev`; it replaces whatever was attached: `gh workflow run release-build.yml --repo Preckster/project-sisu --ref dev -f tag=<tag>`. A failure in the licence check or in the start of the program means the tag itself is not good enough to release: fix it on `dev`, and cut the next version (a tag is never moved). Delete a half-made file from the release with `gh release delete-asset <tag> <file> --repo Preckster/project-sisu`.

**Size and time, and how it was tried (the figures are those of the first trial, with GStreamer; since issue #269 the zip is 60,065,487 bytes and the build takes 19 min 34 s: see [The Windows download](#the-windows-download), "Without GStreamer").** A release can only be published after the pull request is merged, and `workflow_dispatch` takes a workflow file from the default branch, so before the merge the workflow was run for a push to a branch of the pull request, which differed from the final workflow by three temporary changes (the branch added to `push:`, the tag and the release replaced by a fixed name and the commit that was pushed, and the last step, the upload, switched off). Run 48769573482 (commit `ede1c61`, 11 December 2026, 27 min 28 s in all) passed every step: `mach` built `preck-shell` in release mode in 22 min 45 s (the first trial, run 48764111266, built for 27 min 42 s and then failed on the missing `servoshell.exe`, which is why the empty file is made), the licence check printed `Licence check passed: 91 DLLs, each covered by a line of licences\index.txt; GStreamer 1.22.8`, the zip was **118,258,276 bytes (112.8 MiB)** (313.6 MiB, 145 files, before the README, and 146 files once unzipped; `preck-shell.exe` alone is 141 MiB, `avcodec-59.dll` 92.7 MiB), its SHA-256 matched its file, and `preck-shell.exe --check` started from the unzipped copy finished with exit code 0 in about 5 seconds. The upload, and the run for the release event, were not tried before the merge: the run by hand after the merge is the proof of those (issue #234). The Windows check's own download was tried on the same branch after the collecting moved into the script: run 48764110969, the same 91 DLLs and the same files as before, and `SOURCE.txt` named the repository's address and the commit as it did.

### Tests of each crate

`./mach test-unit` runs the tests of Servo's crates and covers none of the crates under `preck/`, so each of those has a `cargo test` step of its own in the workflow. This table has one row for each command, in alphabetical order of the command, so that a pull request that adds a test adds a row of its own and does not touch the rows of another. A command is written as the workflow runs it, less `--locked` and `-- --nocapture`. `etc/ci/check_checks_doc.py`, a step of [Style](#style), fails if this table and the `cargo test` steps of `.github/workflows/build-linux.yml` and `build-windows.yml` disagree, in the commands, in the systems or in the order. **To add a test:** add its step to the workflow (where its command falls in the alphabetical order) and one row here, and nothing else on this page.

| Command | Runs on | What it is |
| --- | --- | --- |
| `cargo test --manifest-path ../ipc-channel-fork/Cargo.toml` | Windows | The tests of our fork of `ipc-channel` ([decision record 0004](decisions/0004-windows-transport.md), issue #91), in a checkout of the commit that the root `Cargo.toml` pins, which the step fetches into a directory beside the checkout. The fork's repository runs no checks of its own, and its Windows back end, which passes every handle between the engine's processes through the first process, can be tested on Windows only: tickets that are given out and redeemed once, in the first process and through a control pipe; numbers that are not handles refused; a message whose handles cannot be had; handles in both directions between a test process and a process that it starts; and a first channel that a started process inherits. Since issue #243 also: a large message (more than about 64 KiB) whose receiver is gone. Each of those four tests runs again in a process of its own and prints what it measured: the first process sends such a message to a process that it started, which holds the receiving end, reads nothing and is then killed, and `send`, which waited until then, returns an error within 5 seconds of the kill (it asks every tenth of a second); with a limit of 3 seconds set, `send` to a process that is there and never reads returns a time-out error; a started process whose large message the first process drops unread gets the error too; and the same in one process. In each, the handles that the message was to take with it are out of the first process's table afterwards, and a channel end among them is closed. ipc-channel's own tests run with them. On Linux the fork's code is ipc-channel's, and whoever changes the fork runs its tests there before the pin moves. |
| `cargo test -p preck-blocker` | Linux and Windows | The content blocker (issue #248, [`design/blocker-lists.md`](design/blocker-lists.md), [decision record 0005](decisions/0005-blocker-library.md)). It builds the matching library, which the build above does not, and runs, with the model's made-up lists and no real one: tests BT1 (the questions of section 5.3, the 29 files of section 7.2 (with the notices part of pull request #256), the seven starts of section 7.3, the files of section 7.4 and the 14 rows of section 9.4), BT4 (a file that fails changes nothing, and one that arrived as named and failed a later check is not asked for twice), BT5 (requests that come in while the lists are being read, made slow, wait, and nothing goes out towards a stopped host) and BT8 (a lists file of the first version, kept in the repository, is read by every later version; a file of a later year with entries, options and rules that this version does not know is read too); the reading of conditions (`!#if`, `!#else`, `!#endif`, which the library takes for comments); and that no source of the crate reaches for the network. BT2 and BT3 are not in this row: BT2 needs the real lists, which may not be shipped yet, and the page test of BT3 has a row of its own, `cargo test -p preck-shell --test blocker_page`. |
| `cargo test -p preck-dom-trial --features boa` | Linux | The trial's checks as unit tests (issue #148, [`design/boa-swap/trial-checks.md`](design/boa-swap/trial-checks.md)): a model of the DOM (an event target, a node, an element and a document) written with the real `#[dom_struct]` and `#[derive(JSTraceable)]` on `js::dom`'s own reflector, run in a Boa context with a job executor and host hooks of ours, one test for each area that the phase 0 trial covered: inheritance, wrapper identity, events, collection (also with a collection at every allocation), jobs, realms and proxies. It is Boa only and builds Boa and Wasmtime, so it is a step of its own and not a package of the row for `preck-js` with `--features boa`. `./mach test-unit` does not cover it. It runs on Linux only for now; the Windows job does not build Boa. |
| `cargo test -p preck-fonts-check` | Linux | Sets what FreeType, the font reader on Linux, says about the repository's test fonts beside what Skrifa says, and, since the Skrifa backend of `servo-fonts` (feature `skrifa_backend`, on by default since step 3) was added, beside what that backend says, and, since step 2, the same for the bitmap test fonts of `components/fonts/tests/support/bitmap-strikes` (colour emoji: which strike is picked, how the measurements are scaled), and fails if they move apart by more than the limits it records (`docs/design/fonts-skrifa.md`, sections 3 and 4). Those tests exist on Linux only, because FreeType is the font backend only there; the other tests (the comparison of screenshots) run everywhere, but the Windows job does not run them. |
| `cargo test -p preck-headless` | Linux | The unit tests of the headless program. |
| `cargo test -p preck-js --no-default-features --features boa` | Linux | The check that nothing in a content process maps executable memory ([below](#no-new-machine-code)). It exists on Linux only, because on Windows it would only skip, so the Windows job does not run it. The job runs it with `--nocapture`, and the row for `cargo test -p preck-js -p preck-js-check --no-default-features --features boa` runs it too, without `--nocapture`; this one is the run that prints the kernel and every check in the log. |
| `cargo test -p preck-js -p preck-js-check -p preck-dom-check --no-default-features --features boa` | Linux | JavaScript engine tests, issue #39, with the stand-in on Boa (`design/boa-swap/stand-in-slice-1.md`): the same test source as the row for `cargo test -p preck-js-check -p preck-dom-check`, built and run once with SpiderMonkey and once with the stand-in on Boa. Both builds must pass. `preck-dom-check` (issue #142, [`design/boa-swap/dom-structs.md`](design/boa-swap/dom-structs.md)) is the model of four DOM structs written with the real `#[dom_struct]` and `#[derive(JSTraceable)]`: what the derive reports and in which order, the `#[no_trace]` and alignment checks that must not compile, and on Boa the probe's inheritance checks. Since #143 ([`design/boa-swap/dom-cells.md`](design/boa-swap/dom-cells.md)) it also holds the tests of `MutNullableDom`, `DomRefCell` and `UnrootedDom` (the last with programs that must not compile). `./mach test-unit` covers none of them. They run on Linux only for now; the Windows job does not build Boa. |
| `cargo test -p preck-js-check -p preck-dom-check` | Linux | JavaScript engine tests, issue #39, and the model of the DOM structs, issue #142, with SpiderMonkey: the same test source as the row for `cargo test -p preck-js -p preck-js-check -p preck-dom-check --no-default-features --features boa`. Both builds must pass. The packages and features of both commands are repeated in `preck/dom-check/tests/compile_fail.rs` (`OUTER`); change them together. `./mach test-unit` covers none of them. They run on Linux only for now; the Windows job does not build Boa. |
| `cargo test -p preck-process` | Linux and Windows | The crate through which every child process is started (issue #90, [`design/process-launch.md`](design/process-launch.md)). It starts a real child, a small program of its own, and tests: that a lockdown's hooks run before the child receives its channels, in a fixed order (the log of the two processes is compared line by line); that a lockdown that fails in the child stops the start before any data is sent; that `--sandbox` on a system with no lockdown is an error and starts nothing; that the program the embedder names is the one that runs; and, from issue #89, that a child that cannot be run, ends without connecting, or ends before it has started is an error and not a wait for ever. On Linux it also runs the test lockdown of issue #92 ([`design/process-lockdown-linux.md`](design/process-lockdown-linux.md)) in a real child: a file that opens elsewhere fails with `PermissionDenied`, in any thread, and the log names the path (a path with a line break stays on one line); a socket of any family and a started program fail and the log names the family and the program (the program started three ways: Rust's `Command`, `fork` and `exec`, and `posix_spawn`, and none is ended by a signal); a call that sets the action for `SIGSYS` does not remove the handler; `socketpair` still works; the child is not killed and ends with exit code 0; the log can also carry the stack of each refusal (`PRECK_LOCKDOWN_STACKS`); and memory that is writable and executable at once is refused when the ban on new machine code is on, and allowed when the engine makes machine code (skipped, with a message, on a kernel older than 6.3). On Windows it also runs the tests of the test token of issue #91 ([decision record 0004](decisions/0004-windows-transport.md)) in a real child, which is started at low integrity: the child reports its integrity level and that `OpenProcess` on the process that started it is refused with "access denied" for `PROCESS_DUP_HANDLE` and for each of fifteen other rights, `PROCESS_TERMINATE` and `SYNCHRONIZE` among them, so that it cannot open that process at all (the same child without the token opens it with every one of them, so the refusals are the token's; the step prints both lists); its first channel is a handle that it inherited; a channel, shared memory and a message too large for one write pass from the child to the first process and back, and between two such children; and 500 messages with a handle each arrive in order (the step prints what one costs the child). Since issue #243 also: the first process sends a large message to a child under the token that keeps the receiving end, reads nothing and is then killed; `send` returns an error within 5 seconds of the kill (the step prints how long it took), a receiving end inside the message is closed, and the launcher has set the limit for a receiver that is there and takes nothing (`LARGE_SEND_LIMIT`, 30 seconds). Since issue #96 also, on Windows: the probe of the pieces of the Windows lockdown ([`design/process-lockdown-windows.md`](design/process-lockdown-windows.md)), which are a test tool; since issue #270 seven of them are what `--sandbox` uses. For each of 22 descriptions of pieces it starts a real child under them, once through the hook alone and once by the launcher; the last of the 22 names no pieces, and is the lockdown that the crate chooses when nobody names one, which is what `--sandbox` gets. The child tries what a lockdown is to refuse (other processes, the user's files and registry, the network, a new program, new machine code, pipes, libraries, a library with a low label, a font from memory, the clipboard) and the step prints what Windows answered to each, on lines that begin `probe|`. Of the child that is started as `--sandbox` starts it, it requires for each of the seven pieces an answer that only that piece gives, and that the same child under the plainest piece answers otherwise (for the piece `low` itself, that the first process is at another level): the level that Windows reports; the limits of the innermost job, and those on the window system, with the clipboard and a new desktop refused; each of the four general policies reported as on, and a library with a low label refused; the policy for the system's fonts reported as on, and a font from memory refused; the policy against child processes reported as on, and a new program refused with the error of that policy and not that of the job; strict handle checks reported as on, and a child of its own that asks about a handle that is not one, or waits for it, ended by Windows; and that handles pass both ways and the child hears on a channel that it made. A requirement that is not met is printed on a line that begins `probe-requirement|`, with the piece's name. It also requires that the plainest piece does what the test token does, that a job of the child's own shows in what the child reads of the innermost job that it is in (one process at most, and with `job-ui` every limit on the window system) and in what it is refused (a new program, a desktop), because "in a job" is true of every child of the launcher; and of the two shapes of the design that Windows reports a restricted token at untrusted integrity, that the child reads those limits, that the child can open no other process, no file of the user and no part of the registry, that handles still reach it from the first process, and that new machine code is refused in the shape that bans it; and that a name that is no piece starts nothing. On a runner it puts a word into the clipboard; elsewhere it leaves the clipboard alone. |
| `cargo test -p preck-shaping-check` | Linux and Windows | The shaping check of issue #53 ([`design/shaping-harfrust.md`](design/shaping-harfrust.md)). |
| `cargo test -p preck-shell --no-default-features` | Linux and Windows | The unit tests of the browser window's parts that need neither the window nor the engine. Among them is the accessibility tree of the window (`preck/shell/src/access.rs`, issue #116), which they read back with AccessKit's own reader and which must have a node, with a name and a role, for every control, and the keyboard focus of the window (`preck/shell/src/focus.rs`, issue #117), which they drive with Tab, Shift+Tab and F6 and which the accessibility tree must report as the focused node, and the address field's text, caret and selection (`preck/shell/src/field.rs` and `access.rs`, issue #118), which they read back from the tree for short, empty, long, accented, backwards and too-far carets, and the self-check's script of what an assistive tool does to the field, and the commands and their keys (`preck/shell/src/commands.rs`, issue #73), which they compare with the page `docs/design/ux/commands.md` (the same names, labels and keys on Windows and on Linux, no key twice, and a source for every key of Firefox and Chrome), so that the page and the code cannot drift. |
| `cargo test -p preck-shell --test blocker_page` | Linux | The page test of the content blocker (issue #248, test BT3 of [`design/blocker-lists.md`](design/blocker-lists.md), `preck/shell/tests/blocker_page.rs`). The test starts a small server on the loopback address, loads a page into the engine with the blocker's lists (two made-up rules), and asks the server what reached it: the page's own document is loaded and is not put to the blocker; a script from another host that the lists stop is put to the blocker and never reaches the server (no connection is made); a script from the page's own host that they let go is put to the blocker and arrives; the icon that the engine asks for when a page names none (`/favicon.ico`) is put to the blocker, stopped by a rule, and never reaches the server; and a script whose server redirects to a host that the lists stop is let go, the blocker is asked again about the address that the redirect points to (`redirect_url`, issue #249), and that address never reaches the server. The same engine then loads a second page of the same server whose head says `<meta name="referrer" content="no-referrer">` (issue #248, round 2): the engine applies the referrer policy before it tells the window about a request, so every request's referrer is empty, and the test checks that the tracker is still asked about as a third party of the tab's address, stopped and never connected to, that the page's own script arrives, and that the redirect's target is stopped. It needs no display, since the engine draws in software, and no network beyond the loopback address. It runs on Linux only: the engine's build for it is the one the window's step has made, and the loopback server is the only part that would differ on Windows. |
| `cargo test -p preck-uia-check` | Windows | The comparison that the UI Automation step of the Windows job makes ([The Windows tree of the browser window](#the-windows-tree-of-the-browser-window), issue #120): the file of expected controls is read, a mistake in it names its line, and a control that lost its name or its type, one that is missing, one that is new and one that moved are each named, and so is a value that the file expects and the field does not hold (issue #118, `value="…"` in the file). It needs no window and no Windows, and runs on Windows only because the step it belongs to does; `cargo test -p preck-uia-check` passes on Linux too. |

## What runs on every pull request, and what does not

**On every pull request** (and every push to `dev` or `main`), in the six jobs above:

| What | Where | Why it is on every pull request |
| --- | --- | --- |
| Debug build of servoshell, with `crown`, `--locked` and warnings as errors | Linux and Windows | A change that does not compile, or that adds a warning, or changes `Cargo.lock` without saying so, is the commonest breakage and must never reach `dev`. Windows is the first target, so it is not left to a later job. |
| Servo's smoke test (`./mach smoketest`) | Linux and Windows | It shows that the program that was built starts and exits. About 2 to 5 seconds. |
| Headless smoke test (`preck-headless smoke`, then again with `--single-process`; on Linux also with `--sandbox`) | Linux and Windows | It shows that pages load, run scripts, lay out and render, that failures are reported, and that runs are isolated; the first run does so with page content in content processes (the default), the second with every page in the servoshell process. On Linux a third run has the test lockdown on, and shows that pages still render when a content process may not open files (fonts, issue #93). Seconds each. |
| Media probe (`etc/ci/check-media-probe.ps1`: `preck-headless load docs/media-probe/media-probe.html`, compared with the expected file) | Windows | The programs were built without GStreamer: `canPlayType` answers `""` for sixteen types and the other interfaces are as they were (issue #269). It runs again on the collected copy of the download. Seconds. |
| The browser window's tree read through UI Automation (`preck-shell.exe` started, then `uia-dump check-tree preck/shell/uia-expected-tree.txt`, and, since issue #117, `uia-dump expect-focused` after each move of the keyboard, and, since issue #118, `set-value`, `select-text`, `expect-value`, `expect-caret` and `expect-selection` on the address field) | Windows | A control that loses its name or its type, a tree that names the wrong control as having the keyboard, or an address field whose text, caret or selection a screen reader cannot read or change, makes a screen reader's view of the window unusable and changes nothing that can be seen, so no other check would notice. The check reads the window through the interface a screen reader uses, since nobody can listen to one here. 21 seconds, and 2 more for its tests (run 48690976561); the keyboard questions added no more than a second (run 48710545800; see [the time it adds](#the-windows-tree-of-the-browser-window)). |
| Unit tests (`./mach test-unit`, 1,117 tests in 66 programs, and the `cargo test` commands of the table [Tests of each crate](#tests-of-each-crate) that are not about the JavaScript engine) | Linux and Windows | They are the project's own safety net. After the build they cost 5 to 11 minutes, which is the price of compiling the tests; running them takes under a minute. |
| JavaScript engine tests (`preck-js-check` and `preck-dom-check`, once with SpiderMonkey and once with Boa) | Linux | They are the test of the plan's central claim, that code written against SpiderMonkey's names means the same on Boa. Seconds to run; the cost is compiling Boa, Wasmtime and the tests. The test that must not compile (`preck/dom-check/tests/compile_fail.rs`) asks Cargo where the built crates are with the packages and features of these two commands, so that it builds nothing; with other arguments the SpiderMonkey build of `mozjs`'s glue ran again inside the test, which took 620 s instead of under a second (run 48729775625). With the same arguments as the step the SpiderMonkey `compile_fail` takes 11.6 s in CI (five runs of `rustc` against the engine's crates), and the step 617 s against 557 s before issue #142, the difference being the compiling of `preck-dom-check` and its tests (run 48762223484).
| Script tests (`./mach test-scripts`) | Linux | They test `mach`'s Python code, which is the same on both systems. |
| Clippy, warnings as errors | Linux | Rust's lints catch mistakes the compiler does not, at a cost of about 8 minutes. |

**Not run on pull requests, and not run anywhere yet.** Each of these needs a decision that is not this job's to make: the rules for our workflows allow no schedule, no manual run and no other trigger, so "less often" can only mean "on a push to `dev` or `main`", and nothing needs that yet.

| What | Measured cost | Why it is left out |
| --- | --- | --- |
| A release build (`--release`) and its smoke test | Linux: build 14 min 49 s. Windows: build 23 min 44 s. Both passed the smoke test. Measured once each, on this pull request, without the unit tests. | The debug build already compiles the same code and runs the same tests. A release build finds only what differs between the profiles (optimisation-dependent bugs, build-time errors in release-only code), and it would roughly double the wait on Windows. **Proposal:** a job that runs on a push to `main` only, so on each release, which is when it matters; it can be copied from the two jobs above with `--release`, and it needs its own pull request. |
| Web Platform Tests (`./mach test-wpt`) | Not measured. Servo runs them in 20 chunks on its own runners, after a build. | Hours of runner time, a release build, and a test image that Servo builds and stores. Our engine is still Servo's, whose results Servo publishes. Worth doing when our changes affect behaviour. |
| Servo's other test commands: `test-devtools`, the C API tests (`servo-capi-tests`), the build of `libservo` with the oldest supported Rust version | Not measured. | Nothing of ours uses them yet. Each can be added as a step when something does. |
| Other platforms: macOS, Linux on ARM, Android, OpenHarmony | Not measured. | Not target platforms yet (the roadmap puts Windows first). |
| Code coverage, benchmarks, and uploads of packages or timings | Not run. | Servo's versions need secrets (the coverage and benchmark services) or artefacts, which the rules forbid. The one artefact we make is the Windows test build, which needs no secret ([The Windows download](#the-windows-download)). |
| `./mach package` | Not run. | It builds the installer and is needed for releases only. On Windows it needs WiX, which the runner does not have. |

## What every workflow has in common

These follow the rules in the ticket for #4. They are the rules of the six checks' workflows; `release-build.yml` (issue #234) is the one workflow with another trigger and a wider permission, and [Releases](#releases) gives its own rules. It uses no third-party action beyond the same pinned `actions/checkout`.

- **Triggers.** `pull_request` with `branches: [main, dev]`, and `push` with `branches: [main, dev]`. Nothing else: no `pull_request_target`, `workflow_run`, `issue_comment`, schedule or manual trigger. A pull request that targets another branch starts nothing, and neither does a push to another branch.
- **Permissions.** `permissions: contents: read` at the top of each file, and nothing wider anywhere. The repository's default token is read-only as well (`gh api repos/Preckster/project-sisu/actions/permissions/workflow` says `"default_workflow_permissions":"read"`).
- **No secrets.** The workflows use none, and the repository has none. `actions/checkout` is told not to keep the token (`persist-credentials: false`).
- **No caches, and one artefact.** Nothing is cached or downloaded between runs, so a pull request cannot leave anything behind for `main` to pick up. The price is that every run fetches its tools afresh; the times below include that. The one thing uploaded is the Windows test build of issue #122, and only for a push to `dev` ([The Windows download](#the-windows-download)); no workflow downloads an artefact.
- **Third-party actions.** Only `actions/checkout`, pinned to a full commit: `3d3c42e5aac5ba805825da76410c181273ba90b1`, which is `v7.0.1`, and, in `build-windows.yml` only, `actions/upload-artifact`, pinned to `cf430e030ddbb5b0abf93d22962f4752f3646cd9`, which is `v7.0.2`. Everything else is a plain shell step.
- **Concurrency.** Each workflow has its own group per pull request (`style-<number>`, and so on). A new push to a pull request cancels the run it makes out of date, which saves runner time on a pull request that is pushed to often. A push to `dev` or `main` is never cancelled and never replaced: its group is the number of its own run (`style-<run id>`), so two pushes close together run side by side, and both run to the end. This is a change (issue #162). The group used to be the branch name, with `cancel-in-progress` off for pushes; that stopped GitHub from cancelling a run in progress, but GitHub allows only one run of a group to wait, and when a newer push arrived it cancelled the one that was waiting. A cancelled run counts as failing and turns the badges in the README red, although nothing failed (it happened on 10 December to the runs for `bda538c`, `424dee7`, `089b81d` and `26612d7`). **The cost:** none of the runs of pushes is dropped any more, so a burst of pushes to `dev` costs the runner time of each one, about 64 minutes for the six checks of a push (the table under "Runner time" below), at the same time and not one after the other. The repository is public, so that time is free,, and a push starts six jobs, where GitHub lets a free account run 20 at once, so three pushes at the same time still fit. If bursts grow, merge fewer pull requests at a time (GitHub documents the rule that a waiting run is replaced in its page on `concurrency`).
- **Retries of downloads on Windows.** `Windows build and test` tries `.\mach fetch` and `.\mach bootstrap-gstreamer` up to four times, waiting 15, 30 and 45 seconds between the tries, and prints a warning that names the command and the try each time it has to try again. It was added after run 48581087451, in which a download of the GStreamer package from Servo's `servo-build-deps` release failed with HTTP 502 ("Bad Gateway") and `Windows build and test` failed for it, on a push to `dev`, with no change of ours. The downloads of `uv` and `cargo-nextest` have the same retry (`Invoke-WebRequest -MaximumRetryCount 4 -RetryIntervalSec 15`). A command that fails four times still fails the job, so a real fault is only delayed by about a minute and a half. A retry that has to be used is shown in the log of the step as `::warning::mach bootstrap-gstreamer failed with exit code 1 (attempt 1 of 4). Trying again in 15 seconds.` The Linux jobs have no retry: their downloads come from the same place, but none has failed.
- **Pinned tools.** `uv` 0.11.16 (Servo's pin), `taplo` 0.10.0 and `cargo-deny` 0.20.2 (the version in `python/servo/platform/base.py`), `cargo-nextest` 0.9.140 (the version in Servo's workflows) and `cargo-binstall` 1.27.0 (the version `./mach bootstrap` installs, which would otherwise compile it for 4 minutes in each job). Each has its SHA-256 sum in the workflow, for Linux and for Windows where it is used on both. To move one, change the version and the sum together, and keep `cargo-deny` the same in `style.yml` and `dependencies.yml`.
- **What is downloaded and not pinned.** `./mach bootstrap` and `.\mach bootstrap-gstreamer` fetch the system packages (`apt`), the Rust toolchain (`rust-toolchain.toml` names the version), GStreamer (Servo's `servo-build-deps` release, a fixed version, with no sum) and the crates (`Cargo.lock` names versions and sums, and `--locked` enforces them). Those are Servo's own steps, run as Servo runs them. The GStreamer download has no checksum in `python/servo/platform/windows.py`; if you want one, it is a change to that file.
- **Runner.** `ubuntu-24.04` and `windows-2022`, not `ubuntu-latest` or `windows-latest`, so that the image changes only when we say so. Each job has a `timeout-minutes`: 10 or 30 for the three fast checks, 120 for `Clippy` and `Linux build and test`, 150 for `Windows build and test`. The limits of the build jobs are several times what the jobs use, so that a slow runner does not fail a good build; a job stuck for longer is cancelled.
- **Gitea runners later.** The steps are plain shell (PowerShell on Windows), plus `actions/checkout`, which Gitea's runners (built on `act`) can also run. The only GitHub specifics are `$GITHUB_PATH`, `$RUNNER_TEMP` and the `github.*` expressions, which `act` supports. The Linux jobs download tools for Linux on x86-64 and use `apt`, `sudo` and `xvfb-run`, so the runner must be that; the line that moves the `apt` mirror is guarded and does nothing where the file it edits does not exist. The Windows job relies on what GitHub's `windows-2022` image has installed (CMake, Ninja, LLVM, Visual Studio's build tools, `rustup`), which a Gitea Windows runner would have to provide as well. Nothing here has been tried on Gitea.

## How long they take

All six jobs start together, so the time a contributor waits is that of the slowest, `Windows build and test`.

### The six checks

Measured on pull request #30 itself (https://github.com/Preckster/project-sisu/pull/30), the run of 9 December 2026 that started at 18:38 UTC, on GitHub-hosted runners (4 cores and 16 GB of memory for both `ubuntu-24.04` and `windows-2022`; the figures differ by a few minutes from run to run, see below).

| Job | Time | Where it went |
| --- | --- | --- |
| `Style` | 2 min 26 s | as before: the checkout, the tools, Rust and `./mach test-tidy` |
| `Dependencies` | 1 min 14 s | as before |
| `Sign-off` | 23 s | as before |
| `Clippy` | 8 min 21 s | checkout 22 s, tools and `./mach bootstrap` 160 s, `./mach clippy` 313 s |
| `Linux build and test` | 19 min 33 s | checkout 27 s, tools 2 s, `./mach bootstrap` 172 s, `crown` 2 s, **build 625 s**, Servo's smoke test 7 s, headless program 10 s and its smoke test 6 s, script tests 7 s, **unit tests 307 s**, `cargo test -p preck-headless` 1 s |
| `Windows build and test` | 31 min 40 s | checkout 58 s, tools 8 s, Rust 49 s, `.\mach fetch` and GStreamer 187 s, `crown` 7 s, **build 874 s**, Servo's smoke test 4 s, headless program 16 s and its smoke test 12 s, **unit tests 672 s** |
| **Wait for all six** | **31 min 44 s** | from the pull request being pushed to the last check finishing |
| **Runner time, all six** | **63 min 37 s** | 2:26 + 1:14 + 0:23 + 8:21 + 19:33 + 31:40, of which 31:40 is Windows |

Where the time goes in the two build jobs: the build itself is about half (46% on Windows, 53% on Linux), compiling and running the unit tests is a quarter to a third (the tests run in 39 s on Linux, 1,117 of them, and in 176 s on Windows, 1,109 of them with one skipped; the rest is compiling them), and the preparation takes under a fifth.

**The figures vary.** Seven runs of the jobs were made while this page was written, each with the jobs as they were at the time:

| Run (what was different) | `Linux build and test` | `Windows build and test` | `Clippy` |
| --- | --- | --- | --- |
| 1. Full debugging information; `./mach bootstrap` compiles `cargo-binstall` | 28 min 47 s (build 10 min 38 s, tests 11 min 47 s) | 46 min 31 s (build 13 min 25 s, tests 28 min 15 s) | 20 min 12 s (the `apt` mirror took 9 min) |
| 2. `cargo-binstall` downloaded, `apt` mirror preferred | 23 min 35 s (build 11 min 24 s, tests 8 min 11 s) | build 18 min 9 s; cancelled by the next push during the tests | 8 min 35 s |
| 3. As 2, with line tables only (the setting the jobs now have) | 17 min 43 s (build 9 min 10 s, tests 5 min 30 s) | 32 min 28 s (build 15 min 54 s, tests 10 min 44 s) | 7 min 50 s |
| 4. As 3, with the headless smoke test (issue #5) and the report of disk and memory (the table above) | 19 min 33 s | 31 min 40 s | 8 min 21 s |
| 5. As 4, with the documents of this page added (the jobs unchanged) | 14 min 36 s | 26 min 25 s | 10 min 5 s |
| 6. As 5, after merging `dev` again (the jobs unchanged; a fast runner for Windows: build 8 min 20 s, tests 8 min 24 s) | 16 min 54 s | 21 min | 7 min 51 s |
| 7. As 6, on the final head of pull request #30 (only documents changed) | 16 min 36 s | 26 min 20 s (build 11 min 41 s, tests 9 min 23 s) | 7 min 14 s |

For the choice of line tables only, one more run measured the Windows build at 11 min 41 s and its unit tests at 9 min 31 s with that setting, on a separate copy of the workflow. The build of the same code on Windows has taken between 8 min 20 s and 18 min 9 s on different runners, so the figures above are not a promise. On Linux, expect 15 to 20 minutes, and on Windows 21 to 35.

### Runner usage

| | `Linux build and test` | `Windows build and test` | `Clippy` |
| --- | --- | --- | --- |
| Runner | `ubuntu-24.04`, 4 cores, 16 GB, 145 GB disk (57 GB used at the start) | `windows-2022`, 4 cores, 16 GB, `D:` for the code and the build output | `ubuntu-24.04`, as for Linux |
| Memory, peak | 6,529 to 6,966 MiB in use over four runs, the file cache not counted (6,966 on the final head) | 11,822 to 15,631 MiB in use over four runs, out of 16,379 MiB: the lowest memory available was 4,077, 3,031, 4,557 and **748 MiB** (see below) | 4,563 to 4,612 MiB over four runs |
| Disk added by the job | 36 GB: `target/` 27 GB, the rest the system packages, the Rust toolchains and the crates | 43 GB on `D:`, at the end | 9 GB (`target/` 2.9 GB) |
| Disk left at the end | 52 GB of 145 GB | 118 GB free on `D:`, 82 GB free on `C:` | 80 GB of 145 GB |

No runner ran out of memory or disk. The margins are: **memory on Windows**, which is small, and **disk on Linux**, where the job used a little under half of the 88 GB the runner has free at the start.

**Memory on Windows, plainly.** Four runs measured it (the measurement was added in run 4, and the sampling is every five seconds, so a shorter dip may have been missed). The lowest memory available, out of 16,379 MiB, was:

| Run | Lowest available | In use at the peak |
| --- | --- | --- |
| 48376366359 (run 4) | 4,077 MiB | 12,302 MiB |
| 48383471592 (run 5) | 3,031 MiB | 13,348 MiB |
| 48390934152 (run 6) | 4,557 MiB | 11,822 MiB |
| 48395214466 (run 7, the final head of pull request #30) | **748 MiB** | **15,631 MiB, about 95%** |

So the job has come within about 0.7 GiB of the runner's memory, and between runs the lowest figure varied by a factor of six. The counter, Windows' "Available MBytes", counts the file cache that Windows can give back as available, so 748 MiB is a real squeeze, not a failure: every one of the four runs passed. We do not know which step the dips came from; the job reports only the lowest figure. Treat the Windows job as one that could fail for lack of memory on a bad run, and look at it first when it does. On Linux the margin is wide (at most 6,966 MiB of 16 GB, in four runs).

**What we propose if a Windows run fails for lack of memory** (none of this has been tried or measured, and none of it weakens what is built), in this order: fewer compiler jobs for the build and for compiling the tests, with `.\mach build -j 3` and `CARGO_BUILD_JOBS=3` set for `.\mach test-unit` (cargo reads that variable), which is slower and keeps fewer compiler processes in memory at once; then no debugging information at all, `CARGO_PROFILE_DEV_DEBUG=0` instead of `line-tables-only`, which makes the object files and the linker's work smaller. The jobs have not been changed, because the four passing runs do not show that either is needed, and each costs minutes on a job that is already the slowest. A failure for lack of memory should be reported in the pull request that finds it, with the run's number, and the fix made in its own pull request.

**Disk.** Both leave room, but not for ever: `target/` will grow as we add crates and as Servo grows. If a job runs out, say so in the pull request that finds it, and propose a fix. The options for disk, none of them tried here and none of them weakening what is built: no debugging information at all (`CARGO_PROFILE_DEV_DEBUG=0`, which makes `target/` smaller); deleting what the runner image carries and we do not need (`/usr/local/lib/android`, `/usr/share/dotnet` and `/opt/ghc` on `ubuntu-24.04`, which Servo's workflows clear with a third-party action that we do not use). Dropping a test or a platform would weaken the checks, and is not on that list.

**Cost.** GitHub rounds each job up to a whole minute when it counts billable time, which makes 3 + 2 + 1 + 9 + 20 + 32 = 67 minutes for one set of runs. This repository is public, and standard GitHub-hosted runners are free for public repositories, so the number GitHub reports as billable is 0 for each of the three build runs (`gh api repos/Preckster/project-sisu/actions/runs/<id>/timing`). On a private repository, Windows minutes count twice. On Gitea runners the cost will be whatever those runners cost: allow about 64 minutes of runner time, 32 of them on Windows, for each push to a pull request, and a Windows runner is needed, which Gitea has to be given.

### The three fast checks

Measured on pull request #17 itself (https://github.com/Preckster/project-sisu/pull/17), first run, commit `e6dbff3`, on GitHub-hosted `ubuntu-24.04` runners.

| Job | Time | Where it went |
| --- | --- | --- |
| `Style` | 2 min 11 s | checkout 22 s, tools 2 s, Rust 19 s, `./mach test-tidy` 82 s |
| `Dependencies` | 1 min 15 s | checkout 24 s, tools under 1 s, Rust 20 s, `cargo deny` 26 s |
| `Sign-off` | 8 s | checkout 5 s, check under 1 s |

A second run, on a throwaway pull request with a badly formatted Rust function (run 48340685342), took 2 min 41 s for `Style`, 1 min 19 s for `Dependencies` and 10 s for `Sign-off`. Expect the first figure to vary by about 30 seconds from run to run.

The check on direct engine calls added one step to `Style` (pull request #47, run 48382787004): the step took 1 s, and `Style` took 2 min 11 s as a whole, which is what it took before. On a throwaway pull request that adds an import to a file that is not on the list (run 48382833215), `Style` failed after 28 s, at that step, and the log named the file.

The licence pages added two steps to `Dependencies` (pull request #277, run 48902437588): installing `cargo-about` took under 1 s, and the check that the pages are up to date took 5 min 30 s. `Dependencies` then took 6 min 48 s as a whole. The time is `cargo about` reading the licence files of the packages of each program (`Cargo.lock` has 1,282 in all), once for each of the three programs and for each of the two variants of Boa.

## How we know that nothing runs for `servo-upstream`

The branch `servo-upstream` holds Servo's own `.github/workflows` in its tree, by design (decision record, sections 3 and 6). Three things keep our workflows away from it, and one was observed.

1. **Our triggers name `main` and `dev` only.** Each file has `push: branches: [main, dev]` and `pull_request: branches: [main, dev]`. A push to `servo-upstream` matches neither. A pull request whose base branch is neither `main` nor `dev` does not match the second. Check: `git grep -n -A2 -E '^  (push|pull_request):' -- .github/workflows`.
2. **Our workflows are not in the branch.** A push runs the workflow files in the tree that was pushed. `servo-upstream` has none of ours.
3. **Servo's workflows in that branch do not start on a push to it.** Read at the tip of `servo-upstream`, every `push:` trigger of Servo's lists branches (`main`, `try`, `release/**`, `gh-readonly-queue/**`) and none of those names matches `servo-upstream`. This is step 3 of "A later upstream merge" in the decision record, and it has to be repeated before each monthly push.
4. **Observed.** After the pull request of #4, the three throwaway pull requests of its demonstrations, the pull request of #16 and its throwaway demonstration, with branches pushed and deleted, `gh api "repos/Preckster/project-sisu/actions/runs?branch=servo-upstream" --jq .total_count` prints `0`, and the list of the head branches of every run in the repository holds no `servo-upstream`. The branches pushed for the throwaway pull requests started pull request runs only, and no run for the push itself. That is the branch filter at work on a branch that is not `main`.

**One gap, outside our workflows.** Two of Servo's workflows (`main.yml`, with `branches: ["**"]`, and `wpt-image.yml`, with no branch list) start on any pull request, whatever its base. A pull request whose **base** is `servo-upstream` would therefore start them, from that branch's own files. No part of our process opens a pull request against `servo-upstream`, since nobody commits to it. Do not open one. The comparison page `https://github.com/Preckster/project-sisu/compare/servo-upstream...dev` is for reading only; do not press "Create pull request" on it.

## Branch protection

These settings are written down here and applied by the owner or the orchestrator. The workers who wrote them cannot apply them.

Two branches are protected, and so is `servo-upstream`:

- **`dev`**, the default branch, where every pull request lands. It has the rules that `main` had before the two-branch flow (`docs/decisions/0002-dev-and-main.md`).
- **`main`**, which moves only at a release. It has the same rules, with one change: only a merge commit can land a pull request on it.
- **`servo-upstream`**, unchanged since #4.

This section gives the changes needed from the state of the repository on 9 December 2026, read with `gh api repos/Preckster/project-sisu/rulesets`. There are three rulesets: `29120974` (`dev: pull requests and checks`), `29118210` (`main: pull requests and checks`) and `29118211` (`servo-upstream: no force pushes, no deletion`). The first two were made from the commands of issue #25 and require `Style`, `Dependencies` and `Sign-off`. Read any of them with `gh api repos/Preckster/project-sisu/rulesets/<id>`.

The change is to add the three jobs of issue #16 to the required checks of `dev` and `main`. It is applied after the pull request that adds the jobs has been merged and the jobs have proved stable, not before: a required check that no workflow produces would never report, and nothing could be merged.

### Rulesets, not classic branch protection

GitHub has two ways to say the same thing: classic branch protection rules (`PUT /repos/{owner}/{repo}/branches/{branch}/protection`) and rulesets (`POST /repos/{owner}/{repo}/rulesets`).[2][3] We use **rulesets**, for these reasons:

- **"No bypass, administrators included" is a field you can read.** A ruleset has a list of actors who may bypass it, and `"bypass_actors": []` is an empty list, which anyone can check. Classic protection says it with `enforce_admins`, and the reading is less direct.
- **The merge methods are part of the rule.** The pull request rule names the methods allowed. Classic rules leave them to the repository's general settings. This matters here: `main` allows `merge` only, and `dev` allows more, though the repository's general settings are the same for both.
- **Opt-in rules.** In a ruleset, "Require linear history" and "Require signed commits" are rules of their own (`required_linear_history`, `required_signatures`). A ruleset that does not contain them leaves both off, and you can see that by reading it. Classic protection needs a separate call to turn signatures on or off.
- **One place to look.** `gh api repos/Preckster/project-sisu/rules/branches/<branch>` lists every rule that applies to a branch, from whatever source.
- **GitHub's own direction.** Rulesets are where GitHub puts new rules.

Classic protection would do the job too. Its costs: no explicit empty bypass list, and the merge methods stay a repository-wide setting. Rulesets cost one more thing: `POST` creates a ruleset and never updates one, so do not run a `POST` twice. To change a ruleset, use `PUT` on its id with the whole body (the rules are replaced, not merged), as the commands below do.[4]

Neither kind is read by Gitea. The mirror (#8) needs its own protection settings.

### The two commands: adding the three build jobs as required checks

Issue #16 adds the jobs `Clippy`, `Linux build and test` and `Windows build and test`. They are not required until the owner or the orchestrator runs the two commands below, **once the jobs have proved stable** (see [Before and after applying](#before-and-after-applying)). Until then they run and report on every pull request, and a red one does not stop a merge.

Each command is a `PUT` on the id of an existing ruleset, with the whole body: the rules are replaced, not merged. Both bodies are what `gh api repos/Preckster/project-sisu/rulesets/<id>` returns today, less the fields GitHub fills in itself (`id`, `source_type`, `source`, `node_id`, `created_at`, `updated_at`, `current_user_can_bypass`, `_links`), with exactly one change in each: three more entries in `required_status_checks`. Run them with `gh` logged in as an account that administers the repository. The names of the checks are those of the jobs; `15368` is the id of the GitHub Actions app, so that only a check made by Actions counts, not a status that someone set by hand with the same name.

**1. `dev`** (ruleset `29120974`, `dev: pull requests and checks`):

```sh
gh api --method PUT repos/Preckster/project-sisu/rulesets/29120974 --input - <<'JSON'
{
  "name": "dev: pull requests and checks",
  "target": "branch",
  "enforcement": "active",
  "bypass_actors": [],
  "conditions": {
    "ref_name": {
      "include": ["refs/heads/dev"],
      "exclude": []
    }
  },
  "rules": [
    { "type": "deletion" },
    { "type": "non_fast_forward" },
    {
      "type": "pull_request",
      "parameters": {
        "required_approving_review_count": 0,
        "dismiss_stale_reviews_on_push": false,
        "required_reviewers": [],
        "require_code_owner_review": false,
        "require_last_push_approval": false,
        "required_review_thread_resolution": false,
        "require_extra_approval_for_unattributed_changes": true,
        "allowed_merge_methods": ["merge", "squash", "rebase"]
      }
    },
    {
      "type": "required_status_checks",
      "parameters": {
        "strict_required_status_checks_policy": false,
        "do_not_enforce_on_create": false,
        "required_status_checks": [
          { "context": "Style", "integration_id": 15368 },
          { "context": "Dependencies", "integration_id": 15368 },
          { "context": "Sign-off", "integration_id": 15368 },
          { "context": "Clippy", "integration_id": 15368 },
          { "context": "Linux build and test", "integration_id": 15368 },
          { "context": "Windows build and test", "integration_id": 15368 }
        ]
      }
    }
  ]
}
JSON
```

**2. `main`** (ruleset `29118210`, `main: pull requests and checks`). The same, with `refs/heads/main`, and with `allowed_merge_methods` `["merge"]` as it is today:

```sh
gh api --method PUT repos/Preckster/project-sisu/rulesets/29118210 --input - <<'JSON'
{
  "name": "main: pull requests and checks",
  "target": "branch",
  "enforcement": "active",
  "bypass_actors": [],
  "conditions": {
    "ref_name": {
      "include": ["refs/heads/main"],
      "exclude": []
    }
  },
  "rules": [
    { "type": "deletion" },
    { "type": "non_fast_forward" },
    {
      "type": "pull_request",
      "parameters": {
        "required_approving_review_count": 0,
        "dismiss_stale_reviews_on_push": false,
        "required_reviewers": [],
        "require_code_owner_review": false,
        "require_last_push_approval": false,
        "required_review_thread_resolution": false,
        "require_extra_approval_for_unattributed_changes": true,
        "allowed_merge_methods": ["merge"]
      }
    },
    {
      "type": "required_status_checks",
      "parameters": {
        "strict_required_status_checks_policy": false,
        "do_not_enforce_on_create": false,
        "required_status_checks": [
          { "context": "Style", "integration_id": 15368 },
          { "context": "Dependencies", "integration_id": 15368 },
          { "context": "Sign-off", "integration_id": 15368 },
          { "context": "Clippy", "integration_id": 15368 },
          { "context": "Linux build and test", "integration_id": 15368 },
          { "context": "Windows build and test", "integration_id": 15368 }
        ]
      }
    }
  ]
}
JSON
```

The ruleset for `servo-upstream` (`29118211`) needs no change. Running a command a second time changes nothing.

Afterwards, read the result (these only read):

```sh
gh api repos/Preckster/project-sisu/rulesets/29120974 --jq '.rules[] | select(.type == "required_status_checks") | .parameters.required_status_checks[].context'
gh api repos/Preckster/project-sisu/rulesets/29118210 --jq '.rules[] | select(.type == "required_status_checks") | .parameters.required_status_checks[].context'
gh api repos/Preckster/project-sisu/rules/branches/dev --jq '.[].type'
gh api repos/Preckster/project-sisu/rules/branches/main --jq '.[].type'
gh api repos/Preckster/project-sisu/rulesets/29118210 --jq '.rules[] | select(.type == "pull_request") | .parameters.allowed_merge_methods'
```

The first two should each print the six names, `Style`, `Dependencies`, `Sign-off`, `Clippy`, `Linux build and test` and `Windows build and test`. The third and fourth should each print `deletion`, `non_fast_forward`, `pull_request` and `required_status_checks` (in some order). The fifth should still print `["merge"]`.

### What each setting does, and why

**`dev`** (the rules `main` had until the two-branch flow)

| Setting | Value | Why |
| --- | --- | --- |
| Changes only through pull requests (`pull_request`) | on, with 0 required approvals | `CONTRIBUTING.md`: "Nothing lands on `dev` or `main` without a pull request." Zero approvals, because GitHub does not let an author approve their own pull request, and today the pull requests are opened and merged from the owner's account. The review still happens, in the pull request, but GitHub does not count it. Raise the number when there is a second maintainer. |
| Required checks (`required_status_checks`) | `Style`, `Dependencies`, `Sign-off` today; with issue #16, also `Clippy`, `Linux build and test` and `Windows build and test` | The point of this page. A pull request cannot be merged until all of them have passed on its latest commit. |
| Checks pinned to GitHub Actions (`integration_id: 15368`) | on | Anyone with write access can set a commit status by hand. Pinning the source means only the real workflow's result counts. |
| Branch must be up to date (`strict_required_status_checks_policy`) | off | With it on, every merge would force every other open pull request to be updated and to run all six checks again, which is about 21 to 35 minutes for the Windows job alone. The checks run again on `dev` after every merge (the `push` trigger), which finds a clash between two pull requests that were each green on their own. |
| No bypass (`bypass_actors: []`) | nobody | With an empty list, even the owner's account goes through a pull request. Note that an administrator can still edit the ruleset itself. |
| Force pushes blocked (`non_fast_forward`) | on | History on `dev` is shared, and the record's history is never rewritten. |
| Deletion blocked (`deletion`) | on | `dev` is the default branch and the repository would be left without one. |
| Merge commits allowed (`allowed_merge_methods` includes `merge`) | on | Every monthly merge of Servo lands on `dev` as a merge commit (decision record 0001, sections 3 and 4). Squash is how every other pull request lands. Rebase is left allowed, as it was on `main`; drop `rebase` from the list if you want GitHub to refuse it. The monthly merge pull request must still be merged with `--merge`, never `--squash` or `--rebase`. |
| Require linear history (`required_linear_history`) | **not in the ruleset, so off** | The rule forbids merge commits, so every monthly merge of Servo would be impossible. |
| Require signed commits (`required_signatures`) | **not in the ruleset, so off** | The rule checks every commit that a pull request brings in, not just the newest. Of the 59,811 commits Servo had when we forked, 38,300 are unsigned, and a monthly merge brings hundreds of Servo's commits, which we cannot sign. Our own commits are signed, and the `Sign-off` check covers exactly the commits that are ours. |

**`main`** (the same rules, except for the one below)

| Setting | Value | Why |
| --- | --- | --- |
| Merge method (`allowed_merge_methods`) | `merge` only | A release is a pull request from `dev` into `main`, and it must be merged with a merge commit. A squash or a rebase would give `main` commits that `dev` does not have, and every later release would conflict with them (`docs/decisions/0002-dev-and-main.md`). With `merge` as the only method, GitHub refuses the other two for any pull request into `main`. |
| Everything else | as for `dev` | Pull requests only, the same required checks pinned to GitHub Actions, no bypass, no force pushes, no deletion, and linear history and signed commits left off for the reasons above. Deletion is blocked because released history is permanent. |

The ruleset does not say that only `dev` may be the head of a pull request into `main`. Nothing in GitHub's rulesets can say it. It is a rule for the people who merge: a pull request into `main` is a release, and a release comes from `dev`.

**`servo-upstream`**

| Setting | Value | Why |
| --- | --- | --- |
| Force pushes blocked (`non_fast_forward`) | on | The branch only ever moves forward along Servo's `main` (decision record, section 3). A forced push would break the "this is pristine Servo" promise and `servo-upstream..dev`, on which the sign-off check relies. |
| Deletion blocked (`deletion`) | on | The branch is the record of the last Servo commit we merged. |
| Anything else | not set | In particular there is no pull request rule and no `update` rule. The branch is moved by an ordinary fast-forward push, directly, once a month: `git push origin "$NEW:refs/heads/servo-upstream"`. Those are not force pushes, so the ruleset lets them through. |

### Before and after applying

- **When to apply the two commands.** After the pull request of issue #16 is merged, the first push run on `dev` has passed all six checks (the merge itself starts it), and the jobs have been seen to pass on a few pull requests in a row, so that nothing red for a reason of the runner holds up a merge. Apply `dev` first, then `main`. Do not apply them in the middle of a release.
- **Open pull requests do not get the new jobs by themselves.** GitHub starts a workflow for a pull request when the pull request is opened or pushed to, and it takes the workflow files from the merge of the branch with its base. A pull request that was last pushed to before #16 was merged has no run of the three new jobs, so, once they are required, it would wait for them for ever. Push to it again (or close and reopen it) to start them. Do this after the commands, and look at each open pull request.
- **A required job that fails for a reason of the runner.** If GitHub changes the image of `ubuntu-24.04` or `windows-2022` and a job fails with no change of ours (the first thing the Windows job prints is the versions of the tools the image provides), the fix is a pull request that adapts the workflow. Until then, nothing can be merged. The commands can be undone with the same `PUT` and the three names taken out, which is the break-glass step; say so in the pull request if it is used.
- Pull requests that were opened before the two-branch flow, against `main`, run under the old triggers. A pull request into `main` that is not a release has no place in the new flow: close it and open it again against `dev`.
- Once the ruleset for `main` has `merge` as its only method (issue #25), the first release shows whether it works as intended: its pull request offers "Create a merge commit" only. Check that the `Sign-off` check passes on it, since it reads a release differently from other pull requests (the section on `Sign-off` above). The build jobs run on that pull request too, since it is a pull request into `main`.
- The decision record asks (section "Consequences for other issues", for #4) that once the branches are protected, someone tries "Sync fork" once to confirm that it is refused. Now that `dev` is the default branch, the button is on `dev`. It should be refused, since it writes to the branch without a pull request. If it is not, tell the owner: classic branch protection has an explicit `allow_fork_syncing` setting (default `false`) that would then be added on top.
- The next monthly move of `servo-upstream` is the real test of its ruleset. Before it, `git push origin servo-upstream:refs/heads/servo-upstream` (the branch pushed to itself, which changes nothing) must still be accepted.
- Issue #16 stays open until the two commands have been run and the reads above give the expected answer.

## Checked against GitHub's documentation

The shape of the bodies of both commands was compared with GitHub's published description of the REST API (the 2022-11-28 version, from `github/rest-api-description`), field by field: the top-level fields `name`, `target`, `enforcement`, `bypass_actors`, `conditions.ref_name.include/exclude` and `rules`, which the update call (`PUT`, operation `repos/update-repo-ruleset`) takes; the rule types `deletion`, `non_fast_forward`, `pull_request` and `required_status_checks`; the five fields that `pull_request` requires (`required_approving_review_count`, `dismiss_stale_reviews_on_push`, `require_code_owner_review`, `require_last_push_approval`, `required_review_thread_resolution`), the two optional ones that GitHub returns for both rulesets (`required_reviewers` and `require_extra_approval_for_unattributed_changes`), and the two that `required_status_checks` requires (`required_status_checks`, `strict_required_status_checks_policy`); `allowed_merge_methods` taking `merge`, `squash` and `rebase`; and `integration_id` as an integer. The bodies were also compared with the output of `gh api repos/Preckster/project-sisu/rulesets/29120974` and of `.../29118210`, read on 9 December 2026: leaving out the fields that GitHub fills in itself (`id`, `source_type`, `source`, `node_id`, `created_at`, `updated_at`, `current_user_can_bypass` and `_links`), the only difference is the three added entries in `required_status_checks`. The commands themselves were not run, because workers may not write through `gh api`.

## Sources

- [1] Servo's lint workflow, kept on `servo-upstream`: `git show origin/servo-upstream:.github/workflows/lint.yml`
- [2] GitHub Docs: REST API endpoints for rules, "Create a repository ruleset": https://docs.github.com/en/rest/repos/rules#create-a-repository-ruleset
- [3] GitHub Docs: Available rules for rulesets: https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/available-rules-for-rulesets
- [4] GitHub Docs: REST API endpoints for rules, "Update a repository ruleset": https://docs.github.com/en/rest/repos/rules#update-a-repository-ruleset
- GitHub Docs: About rulesets: https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/about-rulesets
- GitHub Docs: REST API endpoints for protected branches (classic protection, for comparison): https://docs.github.com/en/rest/branches/branch-protection
- GitHub's REST API description (the schema the bodies were compared with): https://github.com/github/rest-api-description/blob/main/descriptions/api.github.com/api.github.com.2022-11-28.json
- GitHub Docs: Secure use reference (pinning actions to a full commit, least-privilege tokens): https://docs.github.com/en/actions/reference/security/secure-use
- cargo-deny 0.20.2: https://github.com/EmbarkStudios/cargo-deny/releases/tag/0.20.2
