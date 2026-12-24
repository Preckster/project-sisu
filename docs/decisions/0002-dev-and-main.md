<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# 0002: Work lands on `dev`; `main` moves at releases

- **Status:** proposed; it becomes the decision when its pull request is merged
- **Date:** 9 December 2026
- **Issue:** [#25](https://github.com/Preckster/project-sisu/issues/25)
- **Changes:** [0001](0001-servo-fork-layout.md), which until now named `main` as the branch that pull requests and the monthly Servo merge land on. The places in 0001 that did so now say `dev`. What 0001 says about what was done in the past is left as it was.
- **Changed:** 24 December 2026, [#922](https://github.com/preck-dev/project-sisu/issues/922): how [a security release between two ordinary ones](#a-security-release-between-two-ordinary-ones) is made. The same day, [#1057](https://github.com/preck-dev/project-sisu/issues/1057): an ordinary release has a branch of its own too, and `main` is merged back after it.

## The decision

- **`dev` is the default branch.** Every pull request targets `dev` and is squash-merged there, after the same checks as before: `Style`, `Dependencies` and `Sign-off`.
- **The monthly merge of Servo** (0001, section 3) lands on `dev`, by pull request, with a merge commit.
- **A release is a pull request from `dev` into `main`, merged with a merge commit.** It is never squashed and never rebased. Since 0.4.0 it comes from a branch `release/<version>`, which starts at one commit of `dev` and adds one commit with the number and the texts, so that `dev` can go on while the release is checked. Afterwards `main` is merged back into `dev`.
- **A fix that `main` needs between releases is made on `dev`** and released. If it cannot wait for the rest of `dev`, it goes out in [a security release](#a-security-release-between-two-ordinary-ones), whose branch starts at the last tag. Nobody commits to `main` directly, and no pull request is opened against `main` except a release.
- **`servo-upstream` is unchanged.** It is still pristine Servo, moved by a fast-forward push once a month, and no workflow of ours ever runs for it.

`dev` was created from `main` at `87fd0ea`, on 9 December 2026, so the two began in the same place.

## Why

- **A known-good `main`.** `main` changes only when someone decides to cut a release, so it is always a state that the project is willing to call a version. Releases are built from `main` or from our own tags (0001, section 0, cost 2), and now `main` holds nothing that has not been through that decision.
- **A release is one step that can be reviewed.** What a release brings to `main` is one pull request, with one list of commits, one result of the checks and one merge commit. It can be read, approved and, if it has to be, reverted as a unit. Before, each change reached `main` on its own and there was no point at which the whole could be looked at.
- **The checks run twice.** Each change is checked on its pull request into `dev`, and the release is checked again as a whole on its pull request into `main`.

## A security release between two ordinary ones

*Added on 24 December 2026 with issue [#922](https://github.com/preck-dev/project-sisu/issues/922). Release 0.3.1 is the first one made this way.*

When a published version has a fault that people should not have to live with until the next ordinary release, and `dev` holds work that is not meant to be published yet, the release is made from the last release and not from `dev`:

1. **The fix lands on `dev` first,** by an ordinary pull request with all its checks. So no later release can lose it.
2. **A branch `release/<version>` starts at the tag of the last release** (`git switch -c release/0.3.1 v0.3.0`). The fix is taken over from `dev` with `git cherry-pick -x -s <commit>`, which writes down where it comes from. If it does not fit, it is adapted on this branch, and the pull request says what differs from `dev`.
3. **The version number is raised on that branch,** in the places that [`CONTRIBUTING.md`](../../CONTRIBUTING.md#branches-and-releases) names. Nothing else comes along, however small: what is left out needs no testing and no explaining, and the note can say truthfully that only the fault is mended.
4. **A pull request goes from that branch into `main`,** with all the required checks. It is merged with a merge commit, like every release. [`docs/releasing.md`](../releasing.md) applies as it stands; where it reads the tip of `dev` "before the tag", the tip of the release branch is read.
5. **The tag is cut from `main` and the release is published.** Its note says in plain words what is mended and that everybody should update.
6. **`main` is merged back into `dev`,** by a pull request that is merged with a merge commit (`git merge --signoff origin/main` on a branch from `origin/dev`). `dev` then holds the tag, the copied commit and the version number. Without this step the next release would meet the same change twice, once from each side, and could conflict with it. If the two sides differ, `dev`'s form of the fix stays.

The branch is not used again: another security release starts at the newest tag.

## What it costs

- **One more branch to keep right.** Two branches are protected, with their own ruleset each, and the documents have to say which is which. The settings are in `docs/checks.md`.
- **`main` is behind `dev` by design.** A fix that is already on `dev` waits for the next release before it reaches `main`. If something is needed sooner, a release is cut sooner, or, for a security fix, [a release of its own](#a-security-release-between-two-ordinary-ones) is made; the fix is not put on `main` without a release.
- **A release pull request can be large.** GitHub's pull request page shows 250 commits and 300 files at most (0001, section 1). A release with a monthly Servo merge in it is beyond that and is read with the commands in 0001 rather than in the browser. It is merged from the command line if the page fails.
- **One more merge after each release.** A release has commits that `dev` does not have: the merge commit on `main`, and the commit on the release branch that sets the number. So `main` is merged back into `dev` after every release, as in step 6 above. Until 0.3.0 the release pull request came from `dev` itself and changed no file, and `main` was not merged back.
- **The `Sign-off` check reads a release differently.** A release pull request carries every commit that `dev` has gained since the last release, among them the merge commits that GitHub makes on `dev` itself and that carry no sign-off. For a pull request whose base is `main`, the check leaves merge commits out, as it does for a push. Servo's own commits are still left out, because they are reachable from `servo-upstream`. Every other commit is checked on the way into `dev` and again on the way into `main`.

## Rules

These are the rules of issue #25, restated here as the record of them.

1. **`dev` is the default branch**, so a pull request opened without `--base` targets it. Our rule for pull requests (0001, section 7) names `--base dev` all the same.
2. **`dev` is protected like `main` was**: changes through pull requests only, `Style`, `Dependencies` and `Sign-off` required, no force pushes, no deletion and no bypass.
3. **Only a merge commit can land on `main`.** The ruleset for `main` allows the `merge` method and no other. Squashing a release would give `main` commits that `dev` does not have, and every later release would conflict with them. Rebasing would do the same.
4. **The monthly merge of Servo is merged with a merge commit** into `dev` (0001, section 3), and the release that carries it is merged with a merge commit into `main`.
5. **The three workflows run for pull requests into `main` or `dev` and for pushes to `main` or `dev`.** They never run for `servo-upstream`.
6. **Nobody commits to `main` directly**, and a fix is made on `dev` and released, with the rest of `dev` or in [a security release](#a-security-release-between-two-ordinary-ones).

The exact ruleset commands are in `docs/checks.md`, and `CONTRIBUTING.md` says the same to contributors.

## Rejected: keep working on `main` directly

This is how the repository ran until this record. It is simpler, with one branch and one set of settings, and it was right while there was nothing to release. It is rejected because `main` is then the tip of work in progress. The state the project calls a version is whatever happened to be there when someone looked, and there is no step at which a set of changes is read, checked and accepted as a whole. Tags would mark a commit and say nothing about what stood between it and the one before. Adding `dev` later costs more than adding it now, because every ticket, setting and document that names `main` as the place work lands would be changed then, with more of them each month.
