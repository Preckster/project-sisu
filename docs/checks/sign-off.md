<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Sign-off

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

- **The record.** `etc/ci/sign-off-exceptions.txt` holds the full ids, the pull request of each, the commits each squash holds and the `Signed-off-by` line of each, as they were on the pull request (read with `gh api repos/preck-dev/project-sisu/pulls/<n>/commits`).
- **What the check does with it.** A commit without a sign-off is accepted if its full 40-character id is on the list, and for no other reason. A short id, a look-alike commit with the same message, and a commit that lists itself are not accepted. A line in the file that is not a full id, a comment, a blank line or an indented line stops the check with the line named, so that a typing mistake cannot pass quietly. The log marks such a commit `excepted` and says which file.
- **Where it reads the list from.** For a pull request, from `dev`, not from the branch being checked: a pull request that added its own unsigned commit to the list would otherwise excuse itself. A release pull request (into `main`) reads it from `dev` too, because `main` does not have the file until the first release brings it. For a push, it reads the file at the pushed tip, which has been through a pull request already. If the file is not there, the list is empty. The consequence is that a pull request that adds an entry is itself checked without it, which is the point.
- **A fourth, the merge commit of a release (issue #922).** `a1e273dee53914940b1d7f93ebdc63592310311c` ("Release 0.1.0") is on `main` only. GitHub wrote it without a sign-off line; the merge commits of the later releases have one. It was never looked at, because the check leaves merge commits out on a push and on a release. After [a security release](../decisions/0002-dev-and-main.md#a-security-release-between-two-ordinary-ones) `main` is merged back into `dev`, and a pull request into `dev` counts merge commits, so the check would fail on this one. `main` cannot be rewritten.
- **The list is for these four.** Add to it only if a merge has lost its trailers by mistake again, in a pull request of its own that says how it happened, and with the sign-offs of the commits it squashed. Do not use it for anything that can still be fixed in a branch.
- **Tried** on the real history: [what was run](history/sign-off.md).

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
