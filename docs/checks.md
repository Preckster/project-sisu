# Automated checks and branch protection

Every pull request to `dev` or `main` of `Preckster/project-sisu` is checked for code style, for dependencies and their licences, and for a sign-off on each commit. The same three checks run again on every push to `dev` or `main`. Pull requests land on `dev`, and `main` moves only at a release, which is a pull request from `dev` into `main` (`docs/decisions/0002-dev-and-main.md`). This page says what each check does, how to run the same thing on your own machine, how long they take, and which branch protection settings make them binding.

Building and testing the browser engine is not part of these checks. It comes with issue #16.

The workflows follow `docs/decisions/0001-servo-fork-layout.md`, section 6 ("What must be true before #4 adds our workflows" and "What our checks are built from"), and `docs/decisions/0002-dev-and-main.md` for the two branches.

## The three checks

| Check (the name branch protection uses) | Workflow file | What it looks at | Typical run time |
| --- | --- | --- | --- |
| `Style` | `.github/workflows/style.yml` | Servo's tidy lints, the formatting of Rust, Python and TOML files, and the lists of files that call the JavaScript engine directly | 2 min 10 s |
| `Dependencies` | `.github/workflows/dependencies.yml` | Licences, banned crates, security advisories and sources of every crate in `Cargo.lock` | 1 min 15 s |
| `Sign-off` | `.github/workflows/sign-off.yml` | The commit messages of the pull request | 10 s |

The names are the `name:` of each job. There is one job in each workflow and no matrix, so the name of the job is also the name of the check on GitHub. Do not rename a job without changing the branch protection with it.

None of the three has a `paths:` filter. A required check that a filter skips never reports, and a pull request that waits for it can never be merged. The three therefore run on every pull request, whatever it changes.

### Style

**What it does.** It runs two things, in this order: the check on direct engine calls (below), then `./mach test-tidy --no-progress --all`, which is the command Servo's own lint workflow runs for its tidy step.[1] Reading `python/servo/testing_commands.py` shows that `test-tidy` does all of this:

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

**Why there is no separate `./mach fmt --check` step.** `./mach fmt --check` runs the same three formatters (`format_python_files_with_ruff`, `format_toml_files_with_taplo` and `format_with_rustfmt` in the same file) that `./mach test-tidy` already runs, so a second step would only repeat them.

**Left out on purpose: `./mach clippy`.** Servo's lint workflow also runs clippy. Clippy compiles every dependency, which makes it a build, and builds belong to #16. When #16 adds a build job, clippy goes with it.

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

**Advisories change without a change to our code.** The advisory database is fetched afresh at each run. A new advisory can turn this check red on a pull request that touches nothing. Deal with it in a pull request of its own: update the crate, or add the advisory number to `ignore` in `deny.toml` with a comment saying why it is safe, as Servo does.

**Run it yourself.**

```sh
cargo install cargo-deny --version 0.20.2 --locked   # or: ./mach bootstrap
cargo deny --locked --all-features check
cargo deny --locked --all-features check licenses    # one of the four, for speed
```

### Sign-off

**What it does.** Every commit that the pull request adds must have a line like this in its message, as `git commit -s` writes it:

```text
Signed-off-by: Your Name <you@example.org>
```

The line must have a name and an address in angle brackets. The check does not compare it with the author of the commit.

**Which commits it looks at.** Only the pull request's own commits: those reachable from the tip of the branch that are not reachable from the base branch (`dev`, or `main` for a release) and not reachable from `servo-upstream`. Servo's history is never looked at: of the 59,811 commits in `main` when the fork was made, only 12,820 carry a sign-off, and none of them is ours to change (decision record, section 1, and the entry for #4 under "Consequences for other issues"). Merge commits made by a person inside the pull request count, and need a sign-off like any other.

On a push to `dev` or `main`, the check looks at the commits that the push added, with merge commits left out: GitHub writes the merge commit of "Create a merge commit" itself, and it may carry no sign-off. The check on a push is a safety net, since the pull request has already been checked.

**A release pull request (from `dev` into `main`) is read the same way as a push.** It carries every commit that `dev` has gained since the last release. Among them are the merge commits that GitHub wrote on `dev` when it merged a monthly merge of Servo, and those have no sign-off. Each commit was checked on its own pull request into `dev`, so for a pull request whose base is `main` the check leaves merge commits out, and it still leaves out everything on `servo-upstream`. Only our own commits are looked at, however many Servo commits the release brings. Every other pull request, with `dev` as its base, counts merge commits too.

**How it reads the history.** It fetches the whole history without file contents (`fetch-depth: 0` and `filter: tree:0`) and checks out only the `.github` directory, so it takes about ten seconds. It reads commit messages as data and never puts them into a command line.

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

## What every workflow has in common

These follow the rules in the ticket for #4.

- **Triggers.** `pull_request` with `branches: [main, dev]`, and `push` with `branches: [main, dev]`. Nothing else: no `pull_request_target`, `workflow_run`, `issue_comment`, schedule or manual trigger. A pull request that targets another branch starts nothing, and neither does a push to another branch.
- **Permissions.** `permissions: contents: read` at the top of each file, and nothing wider anywhere. The repository's default token is read-only as well (`gh api repos/Preckster/project-sisu/actions/permissions/workflow` says `"default_workflow_permissions":"read"`).
- **No secrets.** The workflows use none, and the repository has none. `actions/checkout` is told not to keep the token (`persist-credentials: false`).
- **No caches or artefacts.** Nothing is cached, uploaded or downloaded between runs, so a pull request cannot leave anything behind for `main` to pick up. The price is that every run fetches its tools afresh; the times below include that.
- **Third-party actions.** Only `actions/checkout`, pinned to a full commit: `3d3c42e5aac5ba805825da76410c181273ba90b1`, which is `v7.0.1`. Everything else is a plain shell step.
- **Concurrency.** Each workflow has its own group per pull request (`style-<number>`, and so on). A new push to a pull request cancels the run it makes out of date. Runs for `dev` and `main` are never cancelled, and use the branch name for the group.
- **Pinned tools.** `uv` 0.11.16 (Servo's pin), `taplo` 0.10.0 and `cargo-deny` 0.20.2 (the version in `python/servo/platform/base.py`). Each has its SHA-256 sum in the workflow. To move one, change the version and the sum together, and keep `cargo-deny` the same in `style.yml` and `dependencies.yml`.
- **Runner.** `ubuntu-24.04`, not `ubuntu-latest`, so that the image changes only when we say so. Each job has a `timeout-minutes`.
- **Gitea runners later.** The steps are plain shell, plus `actions/checkout`, which Gitea's runners (built on `act`) can also run. The only GitHub specifics are `$GITHUB_PATH` and the `github.*` expressions, which `act` supports. The tools are downloaded for Linux on x86-64, so the runner must be that. Nothing here has been tried on Gitea.

## How long they take

Measured on pull request #17 itself (https://github.com/Preckster/project-sisu/pull/17), first run, commit `e6dbff3`, on GitHub-hosted `ubuntu-24.04` runners. The three jobs run side by side, so the time a contributor waits is that of the slowest job.

| Job | Time | Where it went |
| --- | --- | --- |
| `Style` | 2 min 11 s | checkout 22 s, tools 2 s, Rust 19 s, `./mach test-tidy` 82 s |
| `Dependencies` | 1 min 15 s | checkout 24 s, tools under 1 s, Rust 20 s, `cargo deny` 26 s |
| `Sign-off` | 8 s | checkout 5 s, check under 1 s |
| **Wait for all three** | **2 min 15 s** | from the pull request being opened to the last check finishing |
| **Runner time, all three** | **3 min 34 s** | 131 s + 75 s + 8 s |

A second run, on a throwaway pull request with a badly formatted Rust function (run 48340685342), took 2 min 41 s for `Style`, 1 min 19 s for `Dependencies` and 10 s for `Sign-off`: 4 min 10 s of runner time. Expect the first figure to vary by about 30 seconds from run to run.

The check on direct engine calls added one step to `Style` (pull request #47, run 48382787004): the step took 1 s, and `Style` took 2 min 11 s as a whole, which is what it took before. On a throwaway pull request that adds an import to a file that is not on the list (run 48382833215), `Style` failed after 28 s, at that step, and the log named the file.

**Runner usage.** GitHub rounds each job up to a whole minute when it counts billable time, which makes 3 + 2 + 1 = 6 minutes for one set of runs. This repository is public, and standard GitHub-hosted runners are free for public repositories, so the number GitHub reports as billable is 0 (`gh api repos/Preckster/project-sisu/actions/runs/<id>/timing`). On Gitea runners the cost will be whatever those runners cost: allow about 3.5 to 4 minutes of runner time for each push to a pull request.

## How we know that nothing runs for `servo-upstream`

The branch `servo-upstream` holds Servo's own `.github/workflows` in its tree, by design (decision record, sections 3 and 6). Three things keep our workflows away from it, and one was observed.

1. **Our triggers name `main` and `dev` only.** Each file has `push: branches: [main, dev]` and `pull_request: branches: [main, dev]`. A push to `servo-upstream` matches neither. A pull request whose base branch is neither `main` nor `dev` does not match the second. Check: `git grep -n -A2 -E '^  (push|pull_request):' -- .github/workflows`.
2. **Our workflows are not in the branch.** A push runs the workflow files in the tree that was pushed. `servo-upstream` has none of ours.
3. **Servo's workflows in that branch do not start on a push to it.** Read at the tip of `servo-upstream`, every `push:` trigger of Servo's lists branches (`main`, `try`, `release/**`, `gh-readonly-queue/**`) and none of those names matches `servo-upstream`. This is step 3 of "A later upstream merge" in the decision record, and it has to be repeated before each monthly push.
4. **Observed.** After this pull request, and three throwaway pull requests with branches pushed and deleted, `gh api "repos/Preckster/project-sisu/actions/runs?branch=servo-upstream" --jq .total_count` prints `0`, and the list of the head branches of every run in the repository holds no `servo-upstream`. The branches pushed for the throwaway pull requests started pull request runs only, and no run for the push itself. That is the branch filter at work on a branch that is not `main`.

**One gap, outside our workflows.** Two of Servo's workflows (`main.yml`, with `branches: ["**"]`, and `wpt-image.yml`, with no branch list) start on any pull request, whatever its base. A pull request whose **base** is `servo-upstream` would therefore start them, from that branch's own files. No part of our process opens a pull request against `servo-upstream`, since nobody commits to it. Do not open one. The comparison page `https://github.com/Preckster/project-sisu/compare/servo-upstream...dev` is for reading only; do not press "Create pull request" on it.

## Branch protection

These settings are written down here and applied by the owner or the orchestrator. The workers who wrote them cannot apply them.

Two branches are protected, and so is `servo-upstream`:

- **`dev`**, the default branch, where every pull request lands. It has the rules that `main` had before the two-branch flow (`docs/decisions/0002-dev-and-main.md`).
- **`main`**, which moves only at a release. It has the same rules, with one change: only a merge commit can land a pull request on it.
- **`servo-upstream`**, unchanged since #4.

This section gives the changes needed from the state of the repository today. Today there are two rulesets: `29118210` (`main: pull requests and checks`) and `29118211` (`servo-upstream: no force pushes, no deletion`). `dev` has none. Read them with `gh api repos/Preckster/project-sisu/rulesets/<id>`.

They are applied after the pull request that adds this text is merged, not before. Until then `dev` has no workflow that runs for its pull requests, so a required check on `dev` would never report and nothing could be merged.

### Rulesets, not classic branch protection

GitHub has two ways to say the same thing: classic branch protection rules (`PUT /repos/{owner}/{repo}/branches/{branch}/protection`) and rulesets (`POST /repos/{owner}/{repo}/rulesets`).[2][3] We use **rulesets**, for these reasons:

- **"No bypass, administrators included" is a field you can read.** A ruleset has a list of actors who may bypass it, and `"bypass_actors": []` is an empty list, which anyone can check. Classic protection says it with `enforce_admins`, and the reading is less direct.
- **The merge methods are part of the rule.** The pull request rule names the methods allowed. Classic rules leave them to the repository's general settings. This matters here: `main` allows `merge` only, and `dev` allows more, though the repository's general settings are the same for both.
- **Opt-in rules.** In a ruleset, "Require linear history" and "Require signed commits" are rules of their own (`required_linear_history`, `required_signatures`). A ruleset that does not contain them leaves both off, and you can see that by reading it. Classic protection needs a separate call to turn signatures on or off.
- **One place to look.** `gh api repos/Preckster/project-sisu/rules/branches/<branch>` lists every rule that applies to a branch, from whatever source.
- **GitHub's own direction.** Rulesets are where GitHub puts new rules.

Classic protection would do the job too. Its costs: no explicit empty bypass list, and the merge methods stay a repository-wide setting. Rulesets cost one more thing: `POST` creates a ruleset and never updates one, so do not run a `POST` twice. To change a ruleset, use `PUT` on its id with the whole body (the rules are replaced, not merged), as the second command below does.[4]

Neither kind is read by Gitea. The mirror (#8) needs its own protection settings.

### The two commands

Run them with `gh` logged in as an account that administers the repository, in this order. The names of the checks are those of the jobs above; `15368` is the id of the GitHub Actions app, so that only a check made by Actions counts, not a status that someone set by hand with the same name.

**1. A new ruleset for `dev`** (`POST`, once):

```sh
gh api --method POST repos/Preckster/project-sisu/rulesets --input - <<'JSON'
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
          { "context": "Sign-off", "integration_id": 15368 }
        ]
      }
    }
  ]
}
JSON
```

**2. A change to the existing ruleset for `main`** (`PUT`, on id `29118210`). The body is the whole of what `gh api repos/Preckster/project-sisu/rulesets/29118210` returns today, less the fields GitHub fills in itself, with one change: `allowed_merge_methods` is `["merge"]` and no longer `["merge", "squash", "rebase"]`.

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
          { "context": "Sign-off", "integration_id": 15368 }
        ]
      }
    }
  ]
}
JSON
```

The ruleset for `servo-upstream` (`29118211`) needs no change.

Afterwards, read the result (these only read):

```sh
gh api repos/Preckster/project-sisu/rulesets --jq '.[] | [.id, .name, .enforcement] | @tsv'
gh api repos/Preckster/project-sisu/rules/branches/dev --jq '.[].type'
gh api repos/Preckster/project-sisu/rules/branches/main --jq '.[].type'
gh api repos/Preckster/project-sisu/rules/branches/servo-upstream --jq '.[].type'
gh api repos/Preckster/project-sisu/rulesets/29118210 --jq '.rules[] | select(.type == "pull_request") | .parameters.allowed_merge_methods'
gh api repos/Preckster/project-sisu --jq .default_branch
```

The first should list three rulesets. The second and third should each print `deletion`, `non_fast_forward`, `pull_request` and `required_status_checks` (in some order), and the fourth `deletion` and `non_fast_forward` only. The fifth should print `["merge"]`, and the last one `dev`.

### What each setting does, and why

**`dev`** (the rules `main` had until the two-branch flow)

| Setting | Value | Why |
| --- | --- | --- |
| Changes only through pull requests (`pull_request`) | on, with 0 required approvals | `CONTRIBUTING.md`: "Nothing lands on `dev` or `main` without a pull request." Zero approvals, because GitHub does not let an author approve their own pull request, and today the pull requests are opened and merged from the owner's account. The review still happens, in the pull request, but GitHub does not count it. Raise the number when there is a second maintainer. |
| Required checks (`required_status_checks`) | `Style`, `Dependencies`, `Sign-off` | The point of this page. A pull request cannot be merged until all three have passed on its latest commit. |
| Checks pinned to GitHub Actions (`integration_id: 15368`) | on | Anyone with write access can set a commit status by hand. Pinning the source means only the real workflow's result counts. |
| Branch must be up to date (`strict_required_status_checks_policy`) | off | With it on, every merge would force every other open pull request to be updated and to run all three checks again, about 4 minutes each. The three checks run again on `dev` after every merge (the `push` trigger), which finds a clash between two pull requests that were each green on their own. |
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
| Everything else | as for `dev` | Pull requests only, the three checks pinned to GitHub Actions, no bypass, no force pushes, no deletion, and linear history and signed commits left off for the reasons above. Deletion is blocked because released history is permanent. |

The ruleset does not say that only `dev` may be the head of a pull request into `main`. Nothing in GitHub's rulesets can say it. It is a rule for the people who merge: a pull request into `main` is a release, and a release comes from `dev`.

**`servo-upstream`**

| Setting | Value | Why |
| --- | --- | --- |
| Force pushes blocked (`non_fast_forward`) | on | The branch only ever moves forward along Servo's `main` (decision record, section 3). A forced push would break the "this is pristine Servo" promise and `servo-upstream..dev`, on which the sign-off check relies. |
| Deletion blocked (`deletion`) | on | The branch is the record of the last Servo commit we merged. |
| Anything else | not set | In particular there is no pull request rule and no `update` rule. The branch is moved by an ordinary fast-forward push, directly, once a month: `git push origin "$NEW:refs/heads/servo-upstream"`. Those are not force pushes, so the ruleset lets them through. |

### Before and after applying

- Apply them only after this page has been merged into `dev`, and after the checks have run on `dev` at least once (the merge itself does that), so that GitHub knows the three names for it. Apply the `dev` ruleset first, then the change to `main`.
- Pull requests that were opened before this page was merged, against `main`, run under the old triggers. A pull request into `main` that is not a release has no place in the new flow: close it and open it again against `dev`.
- Once the ruleset for `main` is changed, the first release shows whether it works as intended: its pull request offers "Create a merge commit" only. Check that the `Sign-off` check passes on it, since it reads a release differently from other pull requests (the section on `Sign-off` above).
- The decision record asks (section "Consequences for other issues", for #4) that once the branches are protected, someone tries "Sync fork" once to confirm that it is refused. Now that `dev` is the default branch, the button is on `dev`. It should be refused, since it writes to the branch without a pull request. If it is not, tell the owner: classic branch protection has an explicit `allow_fork_syncing` setting (default `false`) that would then be added on top.
- The next monthly move of `servo-upstream` is the real test of its ruleset. Before it, `git push origin servo-upstream:refs/heads/servo-upstream` (the branch pushed to itself, which changes nothing) must still be accepted.
- Issue #25 stays open until the commands have been run and the reads above give the expected answer.

## Checked against GitHub's documentation

The shape of the bodies of both commands was compared with GitHub's published description of the REST API (the 2022-11-28 version, from `github/rest-api-description`), field by field: the top-level fields `name`, `target`, `enforcement`, `bypass_actors`, `conditions.ref_name.include/exclude` and `rules`, which the create call (`POST`) and the update call (`PUT`, operation `repos/update-repo-ruleset`) both take; the rule types `deletion`, `non_fast_forward`, `pull_request` and `required_status_checks`; the five fields that `pull_request` requires (`required_approving_review_count`, `dismiss_stale_reviews_on_push`, `require_code_owner_review`, `require_last_push_approval`, `required_review_thread_resolution`), the two optional ones that GitHub returns for ruleset `29118210` (`required_reviewers` and `require_extra_approval_for_unattributed_changes`), and the two that `required_status_checks` requires (`required_status_checks`, `strict_required_status_checks_policy`); `allowed_merge_methods` taking `merge`, `squash` and `rebase`; and `integration_id` as an integer. The body of the `PUT` was also compared with the output of `gh api repos/Preckster/project-sisu/rulesets/29118210`, read on 9 December 2026: leaving out the fields that GitHub fills in itself (`id`, `source_type`, `source`, `node_id`, `created_at`, `updated_at`, `current_user_can_bypass` and `_links`), the only difference is `allowed_merge_methods`. The commands themselves were not run, because workers may not write through `gh api`.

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
