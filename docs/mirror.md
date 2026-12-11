<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The Gitea mirror

This repository is copied to Preck.Dev's own Gitea server as a backup. GitHub stays the place where work happens. Nobody pushes to the copy on Gitea.

## Where things are

| What | Where |
| --- | --- |
| Source of truth | `https://github.com/Preckster/project-sisu` |
| Backup mirror | `https://gitea.preck.dev/Browser-bot/project-sisu` |
| Issues on Gitea | The same repository, `Browser-bot/project-sisu` |
| Branches that are copied | All of them: `dev` (the default branch on GitHub, where work lands), `main` (releases) and `servo-upstream` (pristine Servo) |

The Gitea repository is **private** for now. Only the `Browser-bot` account and Gitea's administrators can see it. If it is made public later, change this page in the same pull request.

## How it is kept current

The Gitea repository is a pull mirror, created with Gitea's migrate API (`POST /api/v1/repos/migrate` with `"mirror": true` and `"mirror_interval": "10m"`). Gitea itself fetches from GitHub on a ten-minute interval. This design needs no credentials on the GitHub side and no scheduled job on the host, because the GitHub repository is public.

Each sync copies every branch and every tag. A branch that moves, including a forced move, is moved on the mirror too. A branch or tag that is deleted on GitHub is deleted on the mirror at the next sync. Pull request references (`refs/pull/*`) are not copied. No branch is listed by name, so `dev`, `main`, `servo-upstream` and any other branch added later are picked up automatically. `main` moves only at a release, and `dev` moves with every merged pull request, so expect `dev` to be the branch that changes on the mirror.

In practice a new commit reaches the mirror within about twenty minutes. Gitea checks which mirrors are due only every ten minutes, so a mirror that falls just short of being due waits for the next check. The first test of this mirror took 19 minutes. Use the manual sync below when a change is needed sooner.

Because the mirror only pulls, a commit pushed to the Gitea copy would be discarded or would break the sync. Do not push to it.

## Gitea Actions are off

Servo's own workflows sit in `.github/workflows` on some branches (for example `servo-upstream`), and Gitea reads that directory. Gitea Actions are therefore **turned off** for the mirror repository (`has_actions` is `false`), so a sync never starts a workflow on Gitea. When `servo-upstream` and its 28 workflow files first reached the mirror, the repository still showed zero runs. Do not turn Actions on for this repository. Builds and checks run on GitHub.

To confirm it, check that the repository reports Actions as off and has never run anything, even though `servo-upstream` carries Servo's workflow files. (The workflows endpoint lists the workflow files that Gitea finds on the repository's default branch: `main`, three of them, when this was written. GitHub's default branch is now `dev`, and whether Gitea's follows it was not checked. `dev` and `main` carry the same three workflows. That listing alone starts nothing.)

```sh
curl -s -H "Authorization: token ${GITEA_TOKEN}" \
  https://gitea.preck.dev/api/v1/repos/Browser-bot/project-sisu | grep -oE '"has_actions":[^,]*'
curl -s -H "Authorization: token ${GITEA_TOKEN}" \
  https://gitea.preck.dev/api/v1/repos/Browser-bot/project-sisu/actions/runs
```

The first should print `"has_actions":false` and the second should show `"total_count":0`.

Whatever is added to or removed from `.github/` on GitHub, the mirror follows at the next sync. Nothing needs to change on Gitea.

## Issues and completion notes

Gitea allows issues on a pull mirror, so no second repository is needed. Issues, comments and labels live only on Gitea. They are not copied from GitHub, and GitHub never sees them.

Every completed piece of work is noted twice: on the GitHub issue (the record), and as an issue in `Browser-bot/project-sisu` on Gitea. The Gitea issue is titled `GH #<number>: <title of the GitHub issue>`, links to the GitHub issue, and only tracks completion. The backlog itself stays on GitHub.

Do not delete the Gitea repository to fix a sync problem. Deleting it deletes its issues, which exist nowhere else.

One closed issue, "Mirror API test", was left in the repository as evidence that creating, commenting on and closing an issue through the API works.

## What you need

A Gitea access token for the `Browser-bot` account, with permission to read and write repositories and issues. Keep it in a shell variable or a secrets store. Never put it in this repository, in a remote URL that is committed, in a pull request or in a comment. The commands below read it from the variable `GITEA_TOKEN`; set it without echoing it.

## How to check that it is current

Compare the branches and tags on both sides. The two lists should be identical (the `refs/pull/*` lines from GitHub are left out):

```sh
git ls-remote --heads --tags https://github.com/Preckster/project-sisu.git | sort -k2 > github.txt
git -c http.extraHeader="Authorization: token ${GITEA_TOKEN}" \
  ls-remote --heads --tags https://gitea.preck.dev/Browser-bot/project-sisu.git | sort -k2 > gitea.txt
diff github.txt gitea.txt && echo "The mirror is current."
```

A difference right after a push to GitHub is normal for up to twenty minutes. To see when Gitea last pulled:

```sh
curl -s -H "Authorization: token ${GITEA_TOKEN}" \
  https://gitea.preck.dev/api/v1/repos/Browser-bot/project-sisu | grep -oE '"mirror_(updated|interval)":"[^"]*"'
```

`mirror_updated` should be less than about twenty minutes old, and `mirror_interval` should read `10m0s`. The repository page on Gitea also shows "Mirror of ..." with the time of the last sync, and shows an error message if the last sync failed.

## How to trigger a sync by hand

```sh
curl -s -o /dev/null -w "%{http_code}\n" -X POST -H "Authorization: token ${GITEA_TOKEN}" \
  https://gitea.preck.dev/api/v1/repos/Browser-bot/project-sisu/mirror-sync
```

`200` means the sync was queued. It finishes within a minute or two for a small change. The same action is the "Synchronize now" button on the repository's settings page in Gitea.

## If it stops syncing

1. Run the comparison above and read `mirror_updated`. If it is older than about thirty minutes, the mirror has stalled.
2. Open `https://gitea.preck.dev/Browser-bot/project-sisu` and read any error shown under the repository name. Typical causes are GitHub being unreachable, the repository on GitHub being renamed, made private or deleted, or a very large change taking longer than the interval.
3. Trigger a sync by hand. If it works, the stall was temporary.
4. If the address on GitHub changed, update it in the repository's settings on Gitea (Settings, Mirror settings), which keeps the issues. If GitHub has become private, a GitHub token is needed there; ask the owner.
5. If none of that helps, the problem is on the Gitea server. Ask the owner. Gitea's configuration is not changed from this repository's work.
6. The fallback, if Gitea's pull mirror ever cannot be used, is a scheduled job on the host that runs `git fetch --prune` from GitHub and `git push --mirror` to the Gitea repository. It needs the Gitea token and a job on the host, so it needs the owner's approval first. It is not installed.
