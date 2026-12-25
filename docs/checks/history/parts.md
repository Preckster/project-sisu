<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The parts of the build workflows: how they were tried

History, as it was written then. What the checks do now is in [The parts](../build/parts.md).

**Before issue #477,** on pull request #476, `Linux build and test` and `Windows build and test` took 39 and 40 minutes, of which the build itself was 5 and 7.

Every test step that ran before still runs, on the same system and in the same order within its part.

**Tried before the merge: the path of a push to `dev` (issue #477).** A pull request skips the hand-on steps and the jobs `Linux build cache`, `Windows build cache` and `Windows download`, so they were run once on a branch of the pull request (`hampus/477-trial`; its commits differed from the pull request by temporary lines, removed again: the branch added to `push:` and to every test for `refs/heads/dev`, and the step `Save the build cache` replaced by an `echo`, so that the repository's 10 GB of caches and `dev`'s own were not touched). Run 50638499568 (Linux) and run 50638499611 (Windows), commit `1856a28`, 20 December 2026, all jobs green:

| Part | Files in the restored cache | New files, in the tar file | Only read again (names) | Artefact `sccache-added-…` | Collect and hand on |
| --- | --- | --- | --- | --- | --- |
| Linux, build | 7,473 | 40 | 3,092 | 319,763,927 bytes | 9 s |
| Linux, unit tests | 7,473 | 437 | 2,372 | 848,406,702 bytes | 20 s |
| Linux, engine tests | 7,473 | 416 | 3,164 | 974,823,219 bytes | 10 s |
| Linux, page tests | 7,473 | 368 | 1,931 | 651,934,561 bytes | 11 s |
| Windows, build | 3,537 | 1 | 3,038 | 2,650,184 bytes | about 3 s |
| Windows, window | 3,537 | 242 | 2,291 | 637,841,137 bytes | about 11 s |
| Windows, unit tests | 3,537 | 350 | 2,236 | 778,988,998 bytes | about 12 s |

The names of the files that were only read again are 150 to 240 KB of text for a part. Taking the files that a part only read along would have shipped them as well (about 40% of a cache of 5.1 GB for the Linux build part, by average file size: not measured), which is why the lists are separate. `Linux build cache` took 2 min 47 s (the four artefacts downloaded in 53 s; 8.0 GB after unpacking, 5.1 GB after the oldest files were removed to the limit of 5 GiB); `Windows build cache` took 2 min 27 s (5,002,964,250 bytes in 4,006 files, 3,669,778,108 after the trim to 3,500 MiB). Both ran up to and including `Put the cache together`; the save itself, `actions/cache/save`, was not run (the one thing here that was not tried; it is the step that the file had before and that `etc/ci/check_build_cache.py` checks).

The download appears only after all the parts passed. In run 50638499611 the build part had handed the folder on at 14:52:41 UTC (`windows-programs-staged`, 552,441,312 bytes, 43 files); the last part, the unit tests, ended at 15:01:05; `Windows download` ran from 15:01:08 to 15:02:05 and made `windows-test-build-<commit>`, 170,458,731 bytes to download (552,434,738 bytes in 43 files once unpacked: the same layout as before, `preck-shell.exe`, `servoshell.exe`, five DLLs, `resources`, `licences`, `LICENSE`, `README.txt`, `SOURCE.txt`). In a second run on the same branch with a step that fails on purpose in the window part (run 50641675850, commit `7ab7bff`), the build part and the unit tests passed, the window part failed, `Windows download` was **skipped**, no `windows-test-build-<commit>` was made (only `windows-programs-staged`, which nothing points to and which GitHub deletes after a day) and the workflow failed. What this does not show: the run for a push to `dev` itself (the condition `github.ref == 'refs/heads/dev'`) and the actual saving of the cache; the first push to `dev` after the merge is the proof of those.
