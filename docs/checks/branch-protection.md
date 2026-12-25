<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Branch protection

These settings are written down here and applied by the owner or the orchestrator. The workers who wrote them cannot apply them.

Two branches are protected, and so is `servo-upstream`:

- **`dev`**, the default branch, where every pull request lands. It has the rules that `main` had before the two-branch flow (`docs/decisions/0002-dev-and-main.md`).
- **`main`**, which moves only at a release. It has the same rules, with one change: only a merge commit can land a pull request on it.
- **`servo-upstream`**, unchanged since #4.

This page gives the changes needed from the state of the repository on 9 December 2026, read with `gh api repos/Preckster/project-sisu/rulesets`. There are three rulesets: `29120974` (`dev: pull requests and checks`), `29118210` (`main: pull requests and checks`) and `29118211` (`servo-upstream: no force pushes, no deletion`). The first two were made from the commands of issue #25 and require `Style`, `Dependencies` and `Sign-off`. Read any of them with `gh api repos/preck-dev/project-sisu/rulesets/<id>`.

The change is to add the three jobs of issue #16 to the required checks of `dev` and `main`. It is applied after the pull request that adds the jobs has been merged and the jobs have proved stable, not before: a required check that no workflow produces would never report, and nothing could be merged.

## Rulesets, not classic branch protection

GitHub has two ways to say the same thing: classic branch protection rules (`PUT /repos/{owner}/{repo}/branches/{branch}/protection`) and rulesets (`POST /repos/{owner}/{repo}/rulesets`).[2][3] We use **rulesets**, for these reasons:

- **"No bypass, administrators included" is a field you can read.** A ruleset has a list of actors who may bypass it, and `"bypass_actors": []` is an empty list, which anyone can check. Classic protection says it with `enforce_admins`, and the reading is less direct.
- **The merge methods are part of the rule.** The pull request rule names the methods allowed. Classic rules leave them to the repository's general settings. This matters here: `main` allows `merge` only, and `dev` allows more, though the repository's general settings are the same for both.
- **Opt-in rules.** In a ruleset, "Require linear history" and "Require signed commits" are rules of their own (`required_linear_history`, `required_signatures`). A ruleset that does not contain them leaves both off, and you can see that by reading it. Classic protection needs a separate call to turn signatures on or off.
- **One place to look.** `gh api repos/preck-dev/project-sisu/rules/branches/<branch>` lists every rule that applies to a branch, from whatever source.
- **GitHub's own direction.** Rulesets are where GitHub puts new rules.

Classic protection would do the job too. Its costs: no explicit empty bypass list, and the merge methods stay a repository-wide setting. Rulesets cost one more thing: `POST` creates a ruleset and never updates one, so do not run a `POST` twice. To change a ruleset, use `PUT` on its id with the whole body (the rules are replaced, not merged), as the commands below do.[4]

Neither kind is read by Gitea. The mirror (#8) needs its own protection settings.

## The two commands: adding the three build jobs as required checks

Issue #16 adds the jobs `Clippy`, `Linux build and test` and `Windows build and test`. They are not required until the owner or the orchestrator runs the two commands below, **once the jobs have proved stable** (see [Before and after applying](#before-and-after-applying)). Until then they run and report on every pull request, and a red one does not stop a merge.

Each command is a `PUT` on the id of an existing ruleset, with the whole body: the rules are replaced, not merged. Both bodies are what `gh api repos/preck-dev/project-sisu/rulesets/<id>` returns today, less the fields GitHub fills in itself (`id`, `source_type`, `source`, `node_id`, `created_at`, `updated_at`, `current_user_can_bypass`, `_links`), with exactly one change in each: three more entries in `required_status_checks`. Run them with `gh` logged in as an account that administers the repository. The names of the checks are those of the jobs; `15368` is the id of the GitHub Actions app, so that only a check made by Actions counts, not a status that someone set by hand with the same name.

**1. `dev`** (ruleset `29120974`, `dev: pull requests and checks`):

```sh
gh api --method PUT repos/preck-dev/project-sisu/rulesets/29120974 --input - <<'JSON'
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
gh api --method PUT repos/preck-dev/project-sisu/rulesets/29118210 --input - <<'JSON'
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
gh api repos/preck-dev/project-sisu/rulesets/29120974 --jq '.rules[] | select(.type == "required_status_checks") | .parameters.required_status_checks[].context'
gh api repos/preck-dev/project-sisu/rulesets/29118210 --jq '.rules[] | select(.type == "required_status_checks") | .parameters.required_status_checks[].context'
gh api repos/preck-dev/project-sisu/rules/branches/dev --jq '.[].type'
gh api repos/preck-dev/project-sisu/rules/branches/main --jq '.[].type'
gh api repos/preck-dev/project-sisu/rulesets/29118210 --jq '.rules[] | select(.type == "pull_request") | .parameters.allowed_merge_methods'
```

The first two should each print the six names, `Style`, `Dependencies`, `Sign-off`, `Clippy`, `Linux build and test` and `Windows build and test`. The third and fourth should each print `deletion`, `non_fast_forward`, `pull_request` and `required_status_checks` (in some order). The fifth should still print `["merge"]`.

## What each setting does, and why

**`dev`** (the rules `main` had until the two-branch flow)

| Setting | Value | Why |
| --- | --- | --- |
| Changes only through pull requests (`pull_request`) | on, with 0 required approvals | `CONTRIBUTING.md`: "Nothing lands on `dev` or `main` without a pull request." Zero approvals, because GitHub does not let an author approve their own pull request, and today the pull requests are opened and merged from the owner's account. The review still happens, in the pull request, but GitHub does not count it. Raise the number when there is a second maintainer. |
| Required checks (`required_status_checks`) | `Style`, `Dependencies`, `Sign-off` today; with issue #16, also `Clippy`, `Linux build and test` and `Windows build and test` | The point of [the six checks](../checks.md#the-six-checks). A pull request cannot be merged until all of them have passed on its latest commit. |
| Checks pinned to GitHub Actions (`integration_id: 15368`) | on | Anyone with write access can set a commit status by hand. Pinning the source means only the real workflow's result counts. |
| Branch must be up to date (`strict_required_status_checks_policy`) | off | [Below](#why-a-branch-need-not-be-up-to-date). |
| No bypass (`bypass_actors: []`) | nobody | With an empty list, even the owner's account goes through a pull request. Note that an administrator can still edit the ruleset itself. |
| Force pushes blocked (`non_fast_forward`) | on | History on `dev` is shared, and the record's history is never rewritten. |
| Deletion blocked (`deletion`) | on | `dev` is the default branch and the repository would be left without one. |
| Merge commits allowed (`allowed_merge_methods` includes `merge`) | on | Every monthly merge of Servo lands on `dev` as a merge commit (decision record 0001, sections 3 and 4). Squash is how every other pull request lands. Rebase is left allowed, as it was on `main`; drop `rebase` from the list if you want GitHub to refuse it. The monthly merge pull request must still be merged with `--merge`, never `--squash` or `--rebase`. |
| Require linear history (`required_linear_history`) | **not in the ruleset, so off** | The rule forbids merge commits, so every monthly merge of Servo would be impossible. |
| Require signed commits (`required_signatures`) | **not in the ruleset, so off** | The rule checks every commit that a pull request brings in, not just the newest. Of the 59,811 commits Servo had when we forked, 38,300 are unsigned, and a monthly merge brings hundreds of Servo's commits, which we cannot sign. Our own commits are signed, and the `Sign-off` check covers exactly the commits that are ours. |

### Why a branch need not be up to date

With it on, every merge would force every other open pull request to be updated and to run all six checks again, which is about 18 to 24 minutes of waiting for the slowest of them.
The checks run again on `dev` after every merge (the `push` trigger), which finds a clash between two pull requests that were each green on their own.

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

## Before and after applying

- **When to apply the two commands.** After the pull request of issue #16 is merged, the first push run on `dev` has passed all six checks (the merge itself starts it), and the jobs have been seen to pass on a few pull requests in a row, so that nothing red for a reason of the runner holds up a merge. Apply `dev` first, then `main`. Do not apply them in the middle of a release.
- **Open pull requests do not get the new jobs by themselves.** GitHub starts a workflow for a pull request when the pull request is opened or pushed to, and it takes the workflow files from the merge of the branch with its base. A pull request that was last pushed to before #16 was merged has no run of the three new jobs, so, once they are required, it would wait for them for ever. Push to it again (or close and reopen it) to start them. Do this after the commands, and look at each open pull request.
- **A required job that fails for a reason of the runner.** If GitHub changes the image of `ubuntu-24.04` or `windows-2022` and a job fails with no change of ours (the first thing the Windows job prints is the versions of the tools the image provides), the fix is a pull request that adapts the workflow. Until then, nothing can be merged. The commands can be undone with the same `PUT` and the three names taken out, which is the break-glass step; say so in the pull request if it is used.
- Pull requests that were opened before the two-branch flow, against `main`, run under the old triggers. A pull request into `main` that is not a release has no place in the new flow: close it and open it again against `dev`.
- Once the ruleset for `main` has `merge` as its only method (issue #25), the first release shows whether it works as intended: its pull request offers "Create a merge commit" only. Check that the `Sign-off` check passes on it, since it reads a release differently from other pull requests ([Sign-off](sign-off.md)). The build jobs run on that pull request too, since it is a pull request into `main`.
- The decision record asks (section "Consequences for other issues", for #4) that once the branches are protected, someone tries "Sync fork" once to confirm that it is refused. Now that `dev` is the default branch, the button is on `dev`. It should be refused, since it writes to the branch without a pull request. If it is not, tell the owner: classic branch protection has an explicit `allow_fork_syncing` setting (default `false`) that would then be added on top.
- The next monthly move of `servo-upstream` is the real test of its ruleset. Before it, `git push origin servo-upstream:refs/heads/servo-upstream` (the branch pushed to itself, which changes nothing) must still be accepted.
- Issue #16 stays open until the two commands have been run and the reads above give the expected answer.

## Checked against GitHub's documentation

The shape of the bodies of both commands was compared with GitHub's published description of the REST API (the 2022-11-28 version, from `github/rest-api-description`), field by field: the top-level fields `name`, `target`, `enforcement`, `bypass_actors`, `conditions.ref_name.include/exclude` and `rules`, which the update call (`PUT`, operation `repos/update-repo-ruleset`) takes; the rule types `deletion`, `non_fast_forward`, `pull_request` and `required_status_checks`; the five fields that `pull_request` requires (`required_approving_review_count`, `dismiss_stale_reviews_on_push`, `require_code_owner_review`, `require_last_push_approval`, `required_review_thread_resolution`), the two optional ones that GitHub returns for both rulesets (`required_reviewers` and `require_extra_approval_for_unattributed_changes`), and the two that `required_status_checks` requires (`required_status_checks`, `strict_required_status_checks_policy`); `allowed_merge_methods` taking `merge`, `squash` and `rebase`; and `integration_id` as an integer. The bodies were also compared with the output of `gh api repos/preck-dev/project-sisu/rulesets/29120974` and of `.../29118210`, read on 9 December 2026: leaving out the fields that GitHub fills in itself (`id`, `source_type`, `source`, `node_id`, `created_at`, `updated_at`, `current_user_can_bypass` and `_links`), the only difference is the three added entries in `required_status_checks`. The commands themselves were not run, because workers may not write through `gh api`.

## Sources

- GitHub's REST API description (the schema the bodies were compared with): https://github.com/github/rest-api-description/blob/main/descriptions/api.github.com/api.github.com.2022-11-28.json
- [2] GitHub Docs: REST API endpoints for rules, "Create a repository ruleset": https://docs.github.com/en/rest/repos/rules#create-a-repository-ruleset
- [3] GitHub Docs: Available rules for rulesets: https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/available-rules-for-rulesets
- [4] GitHub Docs: REST API endpoints for rules, "Update a repository ruleset": https://docs.github.com/en/rest/repos/rules#update-a-repository-ruleset
- GitHub Docs: About rulesets: https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/about-rulesets
- GitHub Docs: REST API endpoints for protected branches (classic protection, for comparison): https://docs.github.com/en/rest/branches/branch-protection
- GitHub Docs: Secure use reference (pinning actions to a full commit, least-privilege tokens): https://docs.github.com/en/actions/reference/security/secure-use
