<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Fixtures of the blocker's tests

- `model-easylist.txt`, `model-ublock.txt`, `model-own.txt`: the three made-up lists of the model of
  `docs/design/blocker-lists/model/examples.mjs`, byte for byte. The test
  `the_fixtures_are_the_models_lists` compares them with the model, so they cannot drift. They are
  not real lists: every name ends in `.example` or `.invalid`. **No real list is in this repository
  (BL5).**
- `model-lists-1.gz`: the lists file of `docs/design/blocker-lists.md` section 6.2 (with its notices part, as pull request #256 words it) built from the
  three lists, as the first version of this crate reads it. It is kept so that every later version
  can be shown to read it (BF1, test BT8). Do not regenerate it to make a test pass: a version that
  cannot read it is a version that breaks the one file for everybody. It was made with
  `UPDATE_GOLDEN=1 cargo test -p preck-blocker --test lifecycle`. It was made again once, on 11 December 2026, before any release, when pull request #256 changed the model's lists (a rule in EasyList, and the makers' list withdrawing it with `$badfilter`).
