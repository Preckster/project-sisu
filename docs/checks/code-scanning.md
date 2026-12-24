<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Code scanning

**What it covers.** `.github/workflows/codeql.yml` (issue #681) runs GitHub's [CodeQL](https://codeql.github.com/) with its default queries on two things: our Rust code (`rust`) and our workflows (`actions`). The Rust scan reads all the Rust in the repository, Servo's and the tests of our crates included, without building the browser. It leaves out the test pages (`tests/wpt`, `tests/blink_perf_tests`, `tests/dromaeo`, `tests/jquery`, `tests/manual`, `tests/power`) and third-party code that is copied into the repository (`third_party`, `components/script_bindings/third_party`). The crates that Cargo downloads are not what is scanned. C, C++, JavaScript and Python are not scanned.

**When it runs.** Once a week, on Monday at 03:23 UTC, on `dev`, and by hand: `gh workflow run codeql.yml --repo preck-dev/project-sisu --ref dev`. Not for pull requests and not for pushes, so it takes no place in their queue, and nothing waits for it before a merge: a fault it can find may be on `dev` for up to a week. GitHub may start a scheduled run late, and it stops the schedule of a public repository after 60 days without activity; the Actions tab then has a button to start it again. The Rust scan takes well over an hour (83 minutes on 22 December 2026, with the test pages still in).

**Who reads the result.** The maintainer's orchestrator, once a week, after the run: the alerts are under the repository's [Security tab, Code scanning](https://github.com/preck-dev/project-sisu/security/code-scanning), which only people with write access see. A real fault becomes an issue; one that can be used against people goes the private way of [SECURITY.md](../../SECURITY.md) and not into a public issue. A false alarm is dismissed there with the reason. A red run of the workflow is read too: it means that nothing was scanned that week.

**Its rules.** `permissions:` `contents: read` to check out the code and `security-events: write` to upload the results, nothing else. The actions are `actions/checkout` and GitHub's `github/codeql-action` (`init` and `analyze`), each pinned to a full commit (`536ab0cf61cdc964bbc218ac93b5274e7c297b2c` is `v4.39.7`). The Rust scan runs the build scripts and macros of our dependencies to read the code. It uses no cache. It takes the place of GitHub's "default setup" for code scanning, which must be off in the repository's settings: GitHub refuses the results of this workflow while it is on.
