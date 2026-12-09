# Contributing

Thank you for wanting to help. Contributions are welcome. By taking part you agree to follow the [Code of Conduct](CODE_OF_CONDUCT.md).

Nothing of ours can be built or run yet (see the [README](README.md)): the source tree is still Servo's. For now the most useful contributions are to the plan and the documents. The plan is in [ROADMAP.md](ROADMAP.md).

## Reporting a security problem

Do not open a public issue. Follow [SECURITY.md](SECURITY.md).

## Proposing a change

1. **Start with an issue** for anything larger than a typo, so we can agree on the idea before you spend time on it.
2. **Fork** the repository and create a branch for your change.
3. **Keep the change focused.** One pull request should do one thing.
4. **Sign off every commit** (see below).
5. **Add the licence header** to every new file (see below).
6. **Open a pull request** against `main` and explain what it changes and why. Link the issue it relates to.

Nothing lands on `main` without a pull request. Every change is reviewed, and a pull request may be asked to change before it is merged.

Please write documents in British English ("licence", "colour") and in plain language.

## Sign-off (Developer Certificate of Origin)

Every commit must carry a `Signed-off-by` line. It says that you have the right to submit the work under the project's licence, as set out in the Developer Certificate of Origin below. Add it with the `-s` option:

```
git commit -s -m "Describe the change"
```

This adds a line such as:

```
Signed-off-by: Your Name <your-email-address>
```

Use your real name and an email address you control. If you forget, you can fix the last commit with `git commit --amend -s`.

```
Developer Certificate of Origin
Version 1.1

Copyright (C) 2004, 2006 The Linux Foundation and its contributors.

Everyone is permitted to copy and distribute verbatim copies of this
license document, but changing it is not allowed.


Developer's Certificate of Origin 1.1

By making a contribution to this project, I certify that:

(a) The contribution was created in whole or in part by me and I
    have the right to submit it under the open source license
    indicated in the file; or

(b) The contribution is based upon previous work that, to the best
    of my knowledge, is covered under an appropriate open source
    license and I have the right under that license to submit that
    work with modifications, whether created in whole or in part
    by me, under the same open source license (unless I am
    permitted to submit under a different license), as indicated
    in the file; or

(c) The contribution was provided directly to me by some other
    person who certified (a), (b) or (c) and I have not modified
    it.

(d) I understand and agree that this project and the contribution
    are public and that a record of the contribution (including all
    personal information I submit with it, including my sign-off) is
    maintained indefinitely and may be redistributed consistent with
    this project or the open source license(s) involved.
```

## Licence and file header

All of the project's code is under the [Mozilla Public License 2.0](LICENSE). Every new file of ours carries the header below, with a Preck.Dev copyright notice. The licence forbids removing the notice.

For source code, put this at the top of the file, using the comment style of the language (`//` for Rust):

```rust
// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
```

For other file types, use that file's comment style (`#` for shell, Python and TOML). Files that cannot hold comments, such as data files, are covered by the licence of the repository.

Servo's existing files keep the headers they already have. Do not change, replace or add to them, and do not put our header on a file that came from Servo. If you change a file that came from Servo, keep its existing header and notices as they are.
