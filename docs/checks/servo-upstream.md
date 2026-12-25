<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# How we know that nothing runs for `servo-upstream`

The branch `servo-upstream` holds Servo's own `.github/workflows` in its tree, by design (decision record, sections 3 and 6). Three things keep our workflows away from it, and one was observed.

1. **Our triggers name `main` and `dev` only.** Each file has `push: branches: [main, dev]` and `pull_request: branches: [main, dev]`. A push to `servo-upstream` matches neither. A pull request whose base branch is neither `main` nor `dev` does not match the second. Check: `git grep -n -A2 -E '^  (push|pull_request):' -- .github/workflows`.
2. **Our workflows are not in the branch.** A push runs the workflow files in the tree that was pushed. `servo-upstream` has none of ours.
3. **Servo's workflows in that branch do not start on a push to it.** Read at the tip of `servo-upstream`, every `push:` trigger of Servo's lists branches (`main`, `try`, `release/**`, `gh-readonly-queue/**`) and none of those names matches `servo-upstream`. This is step 3 of "A later upstream merge" in the decision record, and it has to be repeated before each monthly push.
4. **Observed.** After the pull request of #4, the three throwaway pull requests of its demonstrations, the pull request of #16 and its throwaway demonstration, with branches pushed and deleted, `gh api "repos/Preckster/project-sisu/actions/runs?branch=servo-upstream" --jq .total_count` prints `0`, and the list of the head branches of every run in the repository holds no `servo-upstream`. The branches pushed for the throwaway pull requests started pull request runs only, and no run for the push itself. That is the branch filter at work on a branch that is not `main`.

**One gap, outside our workflows.** Two of Servo's workflows (`main.yml`, with `branches: ["**"]`, and `wpt-image.yml`, with no branch list) start on any pull request, whatever its base. A pull request whose **base** is `servo-upstream` would therefore start them, from that branch's own files. No part of our process opens a pull request against `servo-upstream`, since nobody commits to it. Do not open one. The comparison page `https://github.com/preck-dev/project-sisu/compare/servo-upstream...dev` is for reading only; do not press "Create pull request" on it.
