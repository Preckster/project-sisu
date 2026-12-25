<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# A process that states too few sandboxing flags is counted (#1114)

Check 53 of [the first process checks what a content process asks for](../process-broker.md).

[Check 51](1029-limits-of-a-new-page.md) adds to what a content process states the sandboxing flags that the constellation has stored for the parent page or the opener, so that stating fewer changes nothing. An honest process states at least those, because its page's active sandboxing flags hold the ones that the page was made with. A process that states fewer is therefore counted and logged like any other refusal:

| Message | What it has to state at least |
| --- | --- |
| a new frame (`ScriptNewIFrame`), a load into a frame (`ScriptLoadedURLInIFrame`), the change of a frame's attributes (`SetFrameTargetSnapshotParams`) | the flags of the parent page |
| a new window (`CreateAuxiliaryWebView`) | the flags of the page that opens it, unless they let popups leave the sandbox (`allow-popups-to-escape-sandbox`) |

A navigation that a page asks for (`LoadUrl`) is not counted: it can name a frame of another page, whose flags an honest process of another site does not know in full. Check 51 adds the parent's flags to that load too.

A `javascript:` load of a frame waits in a task, with the flags that were taken when it was queued. If the frame has left its document and entered one again before the task runs, the task is dropped: its flags are not those of the new parent, and an honest process would be counted.

**Tests:** `test_a_process_cannot_state_fewer_sandboxing_flags` (`components/servo/tests/multiprocess/sandboxing_flags.rs`) loads sandboxed frames and their windows once as they are and once after `ServoTestUtils.stateNoSandboxingFlags()`, which is built with the `testbinding` feature and which a page sees only with the `dom_servo_helpers_enabled` preference (off by default). It gives a page nothing that a process that was taken over does not have.

The browser is built with the feature; with the preference on, a page can make its own script thread state no flags, check 51 adds them all the same, and the only effect is that the page's own process is counted.

The pages of the first test include a window that the empty page of a frame or of a window opens, which shows what [check 51](1029-limits-of-a-new-page.md) stores for those. `test_missing_sandboxing_flags_are_added_before_the_process_is_chosen`, in the same file, sees that a frame and a window of such a process still get content processes of their own.
