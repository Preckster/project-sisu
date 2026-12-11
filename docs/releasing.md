<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Releasing: the checklist for a release that publishes a build

A release that publishes a ready-to-run build hands people a program, and not only source. The program has to carry the licences of its parts and say where its source is, and what the release says of itself has to be true. This page is the list of steps for that, to be ticked for each release (issue #192, from the licence review, #173). Each step names the command or the file that shows it is done.

How a release is cut and merged is in [`CONTRIBUTING.md`](../CONTRIBUTING.md#branches-and-releases). How its build is made and attached is in [checks.md](checks.md#releases). This page repeats neither.

- **Every release publishes a build.** Since issue #234, publishing a release starts the workflow that attaches the Windows zip of the browser window. A pre-release gets the zip in the same way (`v0.2.0-rc.1` did), so the list is gone through for a pre-release too.
- **The package** is what a person downloads: today the one zip, `shell-<version>-windows-x64.zip`. When a release has more than one package, each step is gone through for each of them.
- **Not every step can be ticked today.** Steps 2, 3, 4 and 6 wait for work that is not merged, step 7 for a reading that nobody has done yet, and steps 10 to 13 for a blocker that is not built. [The table below](#what-cannot-be-ticked-today) says what each waits for. Until they can be ticked, no release passes this list.

## How to use it

1. **Before the release pull request is merged** (from `dev` into `main`): run the commands that the steps mark "before the tag". They read the tip of `dev`, which is what the tag will hold, so a fault is found before anything is public.
2. **After the tag is cut and the release is published:** wait for the two files (about 30 minutes), download them, and go through every step. Do this before the release is announced anywhere.
3. **Write down what was found,** in a comment on the release pull request: [the list](#the-list-to-copy) with its ticks, and under each step the lines that its commands printed. A step that is not met is written down as not met, with the issue it waits for. It is never left out.
4. **If a step fails after the release is published:** take the files off the release (`gh release delete-asset <tag> <file> --repo Preckster/project-sisu`), fix the fault on `dev`, and cut the next version. The tag stays where it is (step 1).

The commands are run in the root of a clone of the repository, and need `gh` (signed in; reading is enough), `unzip` and `sha256sum`. Start with these lines, which the steps below use. The downloaded files go into a directory of their own, outside the clone:

```sh
repo=Preckster/project-sisu
tag=v1.2.3                                                # the tag of the release
git fetch origin --tags
dir=$(mktemp -d)
gh release download "$tag" --repo "$repo" --dir "$dir"    # the zip and its .sha256 file
zip=$dir/shell-${tag#v}-windows-x64.zip
( cd "$dir" && sha256sum -c "${zip##*/}.sha256" )         # must print: <the name of the zip>: OK
```

`grep -c` prints how many lines it found. Where a step says that a command must print `0`, the command also ends with an error code, which means nothing here.

## The list to copy

```markdown
Release checklist (docs/releasing.md) for <tag>

- [ ] 1. The build is made from a tag on `main`; the tag has not moved; the commit of the Boa fork that it pins is reachable
- [ ] 2. The licence page is generated for exactly this build and names its tag
- [ ] 3. Each program in the package can show the page, and a file beside the program holds it
- [ ] 4. `docs/licences-native.md` is up to date for every library in the package
- [ ] 5. `LICENSE` is in the package
- [ ] 6. The terms of use and the privacy notice in the package are the approved ones, and the terms do not limit the rights in the source code
- [ ] 7. No font or other third-party file is in the package that is not on the licence page
- [ ] 8. The release note says where the source of the release is
- [ ] 9. Windows: `SOURCE.txt`, the folder `licences`, and the licence check of the build
- [ ] 10. Lists: the lists file holds cleared lists only, and the release check passes
- [ ] 11. Lists: the lists file is a file of its own, the newest published, and its SHA-256 is written down with the build
- [ ] 12. Lists: the licence page, the notices and the licence text are there, and no PLACEHOLDER is left
- [ ] 13. Lists: the lists file is kept, and the store's record names this release
- [ ] 14. The release note claims no more about screen readers than the statement of what works
```

## The licence steps

These eight are the steps of issue #192, in its order.

### 1. The build is made from a tag on `main`

**Rule.** The build is made from a tag on `main`. The tag is never moved and never deleted, and the commit of the Boa fork that the tag pins stays reachable. The address of the source that the package gives (steps 2 and 8) is only as good as the tag: a tag that moves makes it name other source than the build was made from.

**Shown by.**

```sh
git merge-base --is-ancestor "$tag" origin/main && echo "on main" || echo "NOT on main"    # must print: on main
git ls-remote origin "refs/tags/$tag"                                                    # write the commit id down with the tick
unzip -p "$zip" SOURCE.txt | grep -c "$(git rev-parse "$tag^{commit}")"                  # must print: 1 or more (the build is of that commit)
rev=$(git show "$tag:Cargo.lock" | sed -n 's|^source = "git+https://github.com/Preckster/boa?rev=.*#\(.*\)"$|\1|p' | sort -u)
echo "$rev"                                                                              # one full commit id
gh api "repos/Preckster/boa/compare/$rev...preck-0.22" --jq .status                      # must print: ahead, or identical
```

The last command asks whether the fork's branch holds the pinned commit. `preck-0.22` is the branch for Boa 0.22; a later line of Boa has a branch of its own ([decision record 0003](decisions/0003-boa-and-wasmtime.md#2-boa)). Before the tag, the lines that set and print `rev`, with `origin/dev` in place of `"$tag"`, and that last command show it for what the tag will hold.

**What keeps it so.** In the Boa fork, rulesets: its `preck-*` branches only move forward, and its tags never move (`gh api repos/Preckster/boa/rulesets --jq '.[].name'`). In this repository nothing but this rule: `gh api repos/Preckster/project-sisu/rulesets` lists three rulesets, all for branches, and none for tags. So: no `git tag -f`, no forced push of a tag, no `git push --delete origin <tag>`, and no `gh release delete --cleanup-tag`. A release that turns out wrong is followed by the next version. The commit id written down with the tick is how a later reader can tell that the tag is where it was.

### 2. The licence page is generated for exactly this build and names its tag

**Rule.** The page of third-party licences in the package was generated from the crates that this build holds, and its opening paragraph says who makes the build available, where the source is, and the tag (issues #188 and #189).

**Shown by.** The page in the package. Today that is `resources/resource_protocol/license.html`; when issue #189 or #190 moves it, the path below changes with it.

```sh
page=resources/resource_protocol/license.html
unzip -p "$zip" "$page" | grep -c 'made available by Preck.Dev'    # must print: 1
unzip -p "$zip" "$page" | grep -c 'Servo Project</a>'              # must print: 0 (the sentence of Servo's own page)
unzip -p "$zip" "$page" | grep -c 'PLACEHOLDER'                    # must print: 0
unzip -p "$zip" "$page" | grep -c "$tag"                           # must print: 1 or more
```

That the page is the one for this build, and not an older one, is shown by the check that issue #189 adds: its name goes here in the pull request that closes that issue. Before the tag: `git show origin/dev:"$page" | grep -c 'Servo Project</a>'` must print `0`.

**Today.** Not met. The template of the page, `etc/about.hbs`, has the paragraph since issue #188, with the words `PLACEHOLDER: the tag or commit of this build` where the tag belongs. The page itself is a file that was generated once and checked in: it still opens with the sentence of Servo's page, and it lists none of the crates that this fork added. Issue #189 generates it for each program and fills in the tag.

### 3. Each program in the package can show the page, and a file beside the program holds it

**Rule.** A person can read the licences from the program itself, with no network, and can read them without starting it: a file beside the program holds the same page (issue #190; [rule FN7 of the first-run screen](design/first-run.md#52-the-rules) calls it the third file beside `TERMS.txt` and `PRIVACY.txt`).

**Shown by.** The file among the files at the top of the package, and the way of showing the page that issue #190 gives each program. The names of both go here in the pull request that closes that issue.

```sh
unzip -Z1 "$zip" | grep -v / | grep -v -i '\.dll$'     # the files beside the program: the licence page must be one of them
```

**Today.** Not met. The command prints `LICENSE`, `README.txt`, `SOURCE.txt` and `preck-shell.exe`, and `preck-shell.exe` has no way to show the page.

### 4. `docs/licences-native.md` is up to date for every library in the package

**Rule.** Every library in the package that is not a Rust crate, whether it lies beside the program or is linked into it, is in `docs/licences-native.md` with its version, its licence and where its notice is given (issue #191).

**Shown by.** The file `docs/licences-native.md` at the tag, read beside the list of libraries in the package:

```sh
git cat-file -e "$tag:docs/licences-native.md" && echo "the document is there"    # must print: the document is there
unzip -Z1 "$zip" | grep -i '\.dll$' | sort                                        # each of these has its place in the document
```

Before the tag, the first line with `origin/dev` in place of `"$tag"`.

**Today.** Not met: the document does not exist. For the libraries that lie beside the program in the Windows zip, step 9 already holds: each has a line in `licences\index.txt`. What nothing lists yet is the code of other projects that is linked into the program itself.

### 5. `LICENSE` is in the package

**Rule.** The package holds the Mozilla Public License 2.0 as the repository has it.

**Shown by.** The two sums are the same:

```sh
unzip -p "$zip" LICENSE | sha256sum
git show "$tag:LICENSE" | sha256sum
```

The release build fails without the file ([checks.md](checks.md#releases), point 6), so a zip that is attached has it; the two lines show that it is the right one.

### 6. The terms of use and the privacy notice in the package are the approved ones

**Rule.** The package holds the terms of use and the privacy notice in the versions that a lawyer and the owner have approved, and no draft and no placeholder ([rules FN7 to FN9 of the first-run screen](design/first-run.md#52-the-rules)). The terms do not limit the rights that the Mozilla Public License gives in the source code.

**Shown by.** The two files at the top of the package, `TERMS.txt` and `PRIVACY.txt`. The first line of each is its identifier, and it is the identifier of the approved version in the archive of the legal texts (issue #178):

```sh
unzip -p "$zip" TERMS.txt | head -n 1                              # for example terms-0001
unzip -p "$zip" PRIVACY.txt | head -n 1                            # for example privacy-0001
unzip -p "$zip" TERMS.txt PRIVACY.txt | grep -c 'PLACEHOLDER'      # must print: 0
```

Whoever ticks reads `TERMS.txt` and writes down the heading under which it says that the terms do not limit the rights in the source code. The check on release builds that the first-run screen asks for ([test FT5](design/first-run.md#135-ft5-the-words)) covers the same texts inside the program.

**Today.** Not met. No text has been approved (issue #172 is open), the archive does not exist (issue #178), and no program shows a first-run screen, so a package holds neither file: `unzip -Z1 "$zip" | grep -c -E '^(TERMS|PRIVACY)\.txt$'` prints `0`.

### 7. No font or other third-party file is in the package that is not on the licence page

**Rule.** Whatever travels in the package and comes from another project is named on the licence page, with its licence.

**Shown by.** Three lists, and a person who reads the third.

```sh
# Fonts. Must print nothing, or only files that the licence page names.
unzip -Z1 "$zip" | grep -i -E '\.(ttf|otf|ttc|woff2?|pfb|bdf)$'

# Everything that is not the program, a library (step 9), or a file of steps 5, 6 and 9 is a file of the tag.
unzip -Z1 "$zip" | grep -v -E '^(preck-shell\.exe|LICENSE|README\.txt|SOURCE\.txt|TERMS\.txt|PRIVACY\.txt|licences/.*|[^/]*\.dll)$' | grep -v '/$' | sort > "$dir/in-package.txt"
{ git ls-tree -r --name-only "$tag" resources
  git ls-tree -r --name-only "$tag" components/default-resources/resources \
    | sed 's|^components/default-resources/resources/|resources/named_resources/|'; } | sort > "$dir/in-tree.txt"
diff "$dir/in-package.txt" "$dir/in-tree.txt"        # must print nothing

# The files among them that this fork added. Each is ours, or has a row in docs/licences.md and a place on the licence page.
git diff --name-only --diff-filter=A origin/servo-upstream "$tag" -- resources components/default-resources/resources
```

The rest of the files in `in-package.txt` came with Servo. [licences.md](licences.md#files-from-other-projects-that-came-with-servo) says that such files keep the notices Servo left with them and are not listed anywhere, so the commands do not settle them: whoever ticks reads the list and writes down, for each file that is another project's work, where the licence page names it. Before the tag: the `git ls-tree` lines with `origin/dev`.

**Today.** Not met. There is no font in the package, and the 29 other files are all files of the tag (tried on `v0.2.0-rc.1`), none of them added by this fork. Nobody has yet gone through the 29 one by one against the licence page. Two of them are data from other projects, as the commands that fetch them say (`python/servo/bootstrap_commands.py`): `public_domains.txt`, the list of public suffixes from publicsuffix.org, and `hsts_preload.fstmap`, made from the Chromium project's list of sites that are reached over HTTPS only.

### 8. The release note says where the source of the release is

**Rule.** The note of the release on GitHub gives the address of the source at the tag.

**Shown by.**

```sh
gh release view "$tag" --repo "$repo" --json body --jq .body | grep -c "https://github.com/$repo/tree/$tag"    # must print: 1 or more
```

A line such as "Source of this release: `https://github.com/Preckster/project-sisu/tree/<tag>`" is enough. The note is written when the release is created, so this is a step for before publishing as well.

## The licence files of the Windows build

### 9. `SOURCE.txt`, the folder `licences`, and the licence check of the build

**Rule.** The Windows zip holds `SOURCE.txt`, which names the tag, the commit and where the source of the build and of its GStreamer libraries is, and a folder `licences` with the licence text of every library that lies beside the program. The texts and their index are kept in `docs/third-party-licences/windows-build/` (issue #122; [checks.md](checks.md#the-windows-download), "Licences in the download").

**Shown by.** The line that the build's licence check printed, and the files in the zip:

```sh
run=$(unzip -p "$zip" SOURCE.txt | sed -n 's/.*run \([0-9][0-9]*\) of the release build.*/\1/p')
job=$(gh api "repos/$repo/actions/runs/$run/jobs" --jq '.jobs[0].id')
gh api "repos/$repo/actions/jobs/$job/logs" | grep 'Licence check passed'      # one line: how many DLLs, and the GStreamer version
unzip -p "$zip" SOURCE.txt | grep -c "$tag"                                    # must print: 1 or more
unzip -Z1 "$zip" | grep -c -i '\.dll$'                                         # the number of DLLs that the line above names
unzip -p "$zip" licences/index.txt | grep '^gstreamer-version:'                # the GStreamer version that the line above names
```

The check itself fails the build, and nothing is attached, if a DLL has no line in the index, if a text that the index names is missing, or if GStreamer's version is not the one the index was written for. What it cannot know is whether a person read the licences again when the version changed: if `gstreamer-version:` differs from the last release's, write down who read the texts of the new version.

## The blocker's lists

Steps 10 to 13 are what [the specification of the blocker's lists](design/blocker-lists.md) asks of a release, as it stands after the legal review (issue #252). They apply to a package that holds a lists file.

**Today** there is no blocker (issue #248), no lists file and no job that builds one, and by [rule BL5](design/blocker-lists.md#31-the-rules) no list may be shipped yet. So a package holds no lists file, and the four steps are written down as "no lists file in the package". The release check that they name, test BT7, is not written; until it is, the model in `docs/design/blocker-lists/model/` works its cases (`node examples.mjs`), and no real package can be put to it.

### 10. The lists file holds cleared lists only, and the release check passes

**Rule.** The lists file in the package holds no list whose row in the job's table is not cleared (BL5), and the package passes the release check ([test BT7](design/blocker-lists.md#10-tests); [section 10.1](design/blocker-lists.md#101-the-checks-of-a-release-worked) works thirteen packages). The file that the job builds for test builds fails this check, which is what keeps it out of a release.

**Shown by.** What the release check of test BT7 prints for the package.

### 11. The lists file is a file of its own, the newest published, and its SHA-256 is written down

**Rule.** [Rule BJ10](design/blocker-lists.md#81-the-rules): the lists file lies in the package as one file of its own, beside the program. It is never built into the program, and no compiled copy of the lists is in the package. It is the newest file that the job had published when the build was made, and its SHA-256 is in the component list of the build.

**Shown by.** The lines of the release check for these points, and `sha256sum` of the lists file from the package beside the component list of the build and beside the job's record of its newest published file.

**Today.** The component list that the roadmap asks for is not generated yet.

### 12. The licence page, the notices and the licence text are there, and no PLACEHOLDER is left

**Rule.** [Rule BL8](design/blocker-lists.md#31-the-rules) and test BT7:

- for every list in the file, the page of licences and notices shows the lines of [section 3.6](design/blocker-lists.md#36-what-the-browser-shows), and the text of the GNU General Public License, version 3, can be shown from the page with no network;
- that text is among the licence texts of the package, whole and unchanged: 35,149 bytes, SHA-256 `3972dc9744f6499f0f9b2dbf76696f2ae7ad8af9b23dde66d6af86c9dfb36986`;
- the notices in the lists file have a paragraph for each list and end with the same text;
- the package's licence field names the licences of the lists, where the kind of package has such a field (a zip has none);
- the word PLACEHOLDER is nowhere in the notices or in the table of contents. It stands today for three values that are the owner's to give ([note 5 of section 12](design/blocker-lists.md#12-for-the-owner-and-for-the-legal-counsel)).

**Shown by.** The lines of the release check for these points, and `sha256sum` of the licence text in the package beside the sum above.

### 13. The lists file is kept, and the store's record names this release

**Rule.** [Rule BJ9](design/blocker-lists.md#81-the-rules) says: "Each published file is kept while it or a release holding it is offered, and three years after. The job's record is kept for ten years." [Section 8.4](design/blocker-lists.md#84-what-is-kept-worked) works the days. For a release that means three things. The lists file in the package is one that the job published, so it is in the store of published files. The store's record says that this release holds it. And on the day a release stops being offered, because its files are taken off or the release is deleted, that day is written into the record, since the three years are counted from it.

**Shown by.** The entry in the store's record for the SHA-256 of step 11, naming this tag.

**Today.** The store does not exist ([note 4 of section 12](design/blocker-lists.md#12-for-the-owner-and-for-the-legal-counsel)).

## The release note

Step 8 is about the note too.

### 14. The release note claims no more about screen readers than the statement of what works

**Rule.** Whatever the note says about screen readers and other assistive tools, it says no more than the statement at the end of [section 8 of the page-content document](design/accessibility-page-content.md#8-how-honest-a-claim-can-be), which begins "With a preference switched on". The same section names the words that would be untrue of pages; none of them is in the note. The safest note quotes the statement word for word, or says nothing on the subject. The same holds for `README.txt` in the package.

**Shown by.** Every line that these two commands print has been read beside the statement:

```sh
words='screen.?reader|assistive|accessib|NVDA|Narrator|JAWS|VoiceOver|Orca'
gh release view "$tag" --repo "$repo" --json body --jq .body | grep -n -i -E "$words"
unzip -p "$zip" README.txt | grep -n -i -E "$words"
```

If the statement itself has been revised since the last release, the note follows the revised one.

## What cannot be ticked today

As of 11 December 2026.

| Step | What is missing | Waits for |
| --- | --- | --- |
| 2 | The page is not generated for each build, names no tag, and still opens with Servo's sentence | #189 (the template is done: #188) |
| 3 | No file beside the program holds the page, and `preck-shell` cannot show it | #190 |
| 4 | `docs/licences-native.md` does not exist | #191 |
| 6 | No approved terms and no approved privacy notice, no archive, no first-run screen | #172, #178 |
| 7 | The files that came with Servo and travel in the package have not been gone through one by one | A person's reading; #191 for the libraries |
| 10 to 13 | No blocker, no lists file, no release check, no store, no component list | #248 and the follow-ups of the lists' specification |

Steps 1, 5, 8, 9 and 14 can be ticked today.

## Tried

The commands of steps 1 to 9 and 14 were run on 11 December 2026 against the one release that has a zip, the test build `v0.2.0-rc.1`. Its note says that it is a test build made from `dev` and not a release, and it fails the list where it should:

| Step | What the commands printed | Met? |
| --- | --- | --- |
| 1 | The tag is not on `main`. `SOURCE.txt` names the tag's commit; the Boa commit is on `preck-0.22` (`ahead`) | No |
| 2 | `0`, `1`, `0`, `0`: Servo's sentence, and no tag | No |
| 3 | `LICENSE`, `README.txt`, `SOURCE.txt`, `preck-shell.exe` | No |
| 4 | The document is not at the tag; 91 DLLs | No |
| 5 | The two sums are the same | Yes |
| 6 | No `TERMS.txt`, no `PRIVACY.txt` | No |
| 7 | No font; 29 other files, all of the tag, none added by this fork | Not read one by one |
| 8 | `0` | No |
| 9 | `Licence check passed: 91 DLLs, each covered by a line of licences\index.txt; GStreamer 1.22.8`; the tag is in `SOURCE.txt`; 91 DLLs; `gstreamer-version: 1.22.8` | Yes |
| 14 | Nothing, from the note and from `README.txt` | Yes |

Steps 10 to 13 have nothing to be tried on. One command that would be the obvious one does not work with GitHub CLI 2.46.0: `gh run view <run> --log` printed nothing for that run, which is why step 9 reads the log of the job through `gh api`.

## What this list does not hold

- **How to cut, merge and publish a release,** and what to do when the build fails: [`CONTRIBUTING.md`](../CONTRIBUTING.md#branches-and-releases) and [checks.md](checks.md#releases).
- **The checks of a release that other specifications ask for and that are not about licences,** for instance [test UT9 of own requests](design/own-requests.md#129-ut9-release-checks). They come with the features they test.
- **The name and the logo.** The browser has none yet ([README](../README.md#name-and-logo)).

When a step changes, for instance because an issue above is closed, the pull request that closes it changes the step here, takes its row out of the table, and names the command.
