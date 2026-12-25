<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# How the list of excepted commits was tried

History (issue #161), as it was written then. What the check does now is in [Sign-off](../sign-off.md).

- **Tried** (the run block of the workflow, run on the real history; the figures are in the pull request that closed issue #161): the squash `e2be147` alone fails; with the file at the tip of the push it passes; with an unlisted commit without a sign-off on top it fails and names that commit; a short id in the file fails; a commit with the same message and another id fails; a release pull request from a `dev` that has the file passes with the two commits marked `excepted`, and from a `dev` that has not it fails on exactly those two (the figures were taken before the third entry was added); a pull request that lists its own unsigned commit still fails.
