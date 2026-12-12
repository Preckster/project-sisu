<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# 0002: Work lands on `dev`; `main` moves at releases

- **Status:** proposed; it becomes the decision when its pull request is merged
- **Date:** 9 December 2026
- **Issue:** [#25](https://github.com/Preckster/project-sisu/issues/25)
- **Changes:** [0001](0001-servo-fork-layout.md), which until now named `main` as the branch that pull requests and the monthly Servo merge land on. The places in 0001 that did so now say `dev`. What 0001 says about what was done in the past is left as it was.

## The decision

- **`dev` is the default branch.** Every pull request targets `dev` and is squash-merged there, after the same checks as before: `Style`, `Dependencies` and `Sign-off`.
- **The monthly merge of Servo** (0001, section 3) lands on `dev`, by pull request, with a merge commit.
- **A release is a pull request from `dev` into `main`, merged with a merge commit.** It is never squashed and never rebased.
- **A fix that `main` needs between releases is made on `dev`** and released. Nobody commits to `main` directly, and no pull request is opened against `main` except a release.
- **`servo-upstream` is unchanged.** It is still pristine Servo, moved by a fast-forward push once a month, and no workflow of ours ever runs for it.

`dev` was created from `main` at `87fd0ea`, on 9 December 2026, so the two began in the same place.

## Why

- **A known-good `main`.** `main` changes only when someone decides to cut a release, so it is always a state that the project is willing to call a version. Releases are built from `main` or from our own tags (0001, section 0, cost 2), and now `main` holds nothing that has not been through that decision.
- **A release is one step that can be reviewed.** What a release brings to `main` is one pull request, with one list of commits, one result of the checks and one merge commit. It can be read, approved and, if it has to be, reverted as a unit. Before, each change reached `main` on its own and there was no point at which the whole could be looked at.
- **The checks run twice.** Each change is checked on its pull request into `dev`, and the release is checked again as a whole on its pull request into `main`.

## What it costs

- **One more branch to keep right.** Two branches are protected, with their own ruleset each, and the documents have to say which is which. The settings are in `docs/checks.md`.
- **`main` is behind `dev` by design.** A fix that is already on `dev` waits for the next release before it reaches `main`. If something is needed sooner, a release is cut sooner; the fix is not put on `main` by itself.
- **A release pull request can be large.** GitHub's pull request page shows 250 commits and 300 files at most (0001, section 1). A release with a monthly Servo merge in it is beyond that and is read with the commands in 0001 rather than in the browser. It is merged from the command line if the page fails.
- **A merge commit on `main` that `dev` does not have.** Each release leaves one merge commit on `main` only. It changes no file, so `dev` is not merged back, and the next release is not affected by it.
- **The `Sign-off` check reads a release differently.** A release pull request carries every commit that `dev` has gained since the last release, among them the merge commits that GitHub makes on `dev` itself and that carry no sign-off. For a pull request whose base is `main`, the check leaves merge commits out, as it does for a push. Servo's own commits are still left out, because they are reachable from `servo-upstream`. Every other commit is checked on the way into `dev` and again on the way into `main`.

## Rules

These are the rules of issue #25, restated here as the record of them.

1. **`dev` is the default branch**, so a pull request opened without `--base` targets it. Our rule for pull requests (0001, section 7) names `--base dev` all the same.
2. **`dev` is protected like `main` was**: changes through pull requests only, `Style`, `Dependencies` and `Sign-off` required, no force pushes, no deletion and no bypass.
3. **Only a merge commit can land on `main`.** The ruleset for `main` allows the `merge` method and no other. Squashing a release would give `main` commits that `dev` does not have, and every later release would conflict with them. Rebasing would do the same.
4. **The monthly merge of Servo is merged with a merge commit** into `dev` (0001, section 3), and the release that carries it is merged with a merge commit into `main`.
5. **The three workflows run for pull requests into `main` or `dev` and for pushes to `main` or `dev`.** They never run for `servo-upstream`.
6. **Nobody commits to `main` directly**, and a fix is made on `dev` and released.

The exact ruleset commands are in `docs/checks.md`, and `CONTRIBUTING.md` says the same to contributors.

## Rejected: keep working on `main` directly

This is how the repository ran until this record. It is simpler, with one branch and one set of settings, and it was right while there was nothing to release. It is rejected because `main` is then the tip of work in progress. The state the project calls a version is whatever happened to be there when someone looked, and there is no step at which a set of changes is read, checked and accepted as a whole. Tags would mark a commit and say nothing about what stood between it and the one before. Adding `dev` later costs more than adding it now, because every ticket, setting and document that names `main` as the place work lands would be changed then, with more of them each month.
