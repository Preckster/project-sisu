<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The Windows tree of the window: times and trials

History, as it was written then. What the checks do now is in [The Windows tree](../build/windows-tree.md).

The first Windows run showed two differences between AccessKit and UI Automation, both dealt with: `uia-dump` did not name UI Automation's type 50013 (it prints `RadioButton` now), and the description field has no Text pattern, so its value is read with `expect-value-ends`.

**Neither run could be tried on Windows when it was written** (the code was built and run on Linux only); the first run of the Windows check is where a difference between what AccessKit says and what UI Automation reports (the type of a `Document`, the name of a text) would show.

**The time it adds.** On the pull request that added it (run 48690976561, commit `dfc435c`) the step took **21 seconds**, of which the build of `uia-dump` was 9 s (the `windows` crate and the new crate; everything else was already built), and the unit tests of `preck-uia-check` took 2 s: **23 seconds on a job of 41 min 30 s**, about 1%. It is longer only when the tree is wrong: the comparison then looks again for ten seconds, and the step does it twice (before and after the press), so the step took 34 s in the failing run below.

**Tried (issue #120).** On a throwaway pull request (#211, closed, branch deleted) whose only change was the empty name of the address field (`strings::ADDRESS`), run 48690982309 failed in this step and named the control; the unit tests that follow it still ran, and nothing was left running (job 149665981501, https://github.com/Preckster/project-sisu/actions/runs/48690982309/job/149665981501). The same code with the name in place passed (run 48690976561). The self-check of the window and the tests of `preck-shell` failed on the throwaway branch too, as they should; this step is what shows a screen reader's side of it, with the control, its place and what to do.

**Real key presses** were tried once, on a throwaway branch ([shell.md](../../shell.md#the-dump-from-the-windows-runner)), and moved the keyboard as the unit tests say.

*The time it adds.* In the run of the pull request that added it (run 48710545800, commit `8e34fdb`) the five questions took 0.11 seconds, and the whole step 18 seconds. *Tried.* On a throwaway branch (`trial/117-focus-fails`, run 48710673404) whose only change was that the tree always says the page has the keyboard, the step failed in the three places where it is not so, and named each, and the checks of names and types and the press of Reload still passed:

```text
uia-dump: PASS expect-focused Image "Page": the keyboard is on it
uia-dump: focus "Reload": done
uia-dump: FAIL expect-focused Button "Reload": the keyboard is on Image "Page"
uia-dump: focus "Address": done
uia-dump: FAIL expect-focused Edit "Address": the keyboard is on Image "Page"
uia-dump: focus "New tab": done
uia-dump: FAIL expect-focused TabItem "New tab": the keyboard is on Image "Page"
uia-dump: focus "Page": done
uia-dump: PASS expect-focused Image "Page": the keyboard is on it
```
