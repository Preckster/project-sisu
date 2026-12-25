<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Documents only

**What is skipped, and when (issue #566).** `Linux build and test` and `Windows build and test` each begin with a small job (`Linux changed files` and `Windows changed files`) that runs `python3 etc/ci/builds_needed.py decide`; `Clippy`, which is one job, runs it in its second step. It reads the list of files that the pull request changes: the checked-out merge commit against its first parent, the base branch, with a renamed file listed under both names. The builds are skipped only when **all** of this holds:

- the run is for a pull request into `dev`;
- its branch does not begin with `upstream-merge/`, the name of a monthly merge of Servo;
- every changed file is under `docs/` and is Markdown or a picture (`.md`, `.png`, `.jpg`, `.jpeg`, `.gif`, `.webp`, `.svg`);
- none of them is a document that a build or a test reads (`READ_BY_TESTS` in the script), or one of the licence texts in `docs/third-party-licences/`, which go into the Windows download.

In every other case everything is built, as before: a push to `dev` or `main`, a release, a merge of Servo, a change to any other file (`README.md`, a program or data under `docs/`, a workflow), an empty list. `Style`, `Dependencies` and `Sign-off` always run.

**What a skip looks like.** On Linux and Windows the parts show as skipped; in `Clippy` the steps that lint do. The check that the rulesets require still runs, passes, and says "Nothing was built" and why, in a notice and in its summary. On Linux and Windows it passes in that case only if the first job succeeded and said `build=false` and the parts were skipped. **A first job (in `Clippy`: the step that decides) that fails or is cancelled makes the check fail or be cancelled**, neither of which passes, and no build starts. A check that GitHub skips counts as passed by a ruleset, which is why the required check is never skipped while its run goes on.

**The documents that are read.** The tests compare some documents with the code, for example the table of [`design/ux/commands.md`](../design/ux/commands.md). The step `python3 etc/ci/builds_needed.py check` of `Style` reads the code (all of it outside `docs/`, and the programs in `docs/` that this code names) and fails when it names a document that would be skipped. Add the document to `READ_BY_TESTS`; if the code only names it, in a message for instance, add the file and the name to `ONLY_NAMED`. The check reads names written in the code. It does not see a name inside a longer string with spaces in Rust or Python (`"cat docs/design/proxy.md"`), a program that lists a folder of `docs/` and reads what it finds, or one that puts a name together from pieces: add the documents of such a program to `READ_BY_TESTS` by hand. **Run it yourself**, from the root of any checkout: `python3 etc/ci/builds_needed.py check`.
