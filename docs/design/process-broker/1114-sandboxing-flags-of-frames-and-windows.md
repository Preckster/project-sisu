<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The sandboxing flags of new frames and windows (#1114)

Check 49 of [the first process checks what a content process asks for](../process-broker.md).

A content process says which sandboxing flags a frame or a window that its page makes starts with. The constellation now keeps, for each pipeline, the flags that it made the page with, and takes them as the least that applies:

| What the process says | What is added if it is missing |
| --- | --- |
| a new frame (`ScriptNewIFrame`), a load into a frame (`ScriptLoadedURLInIFrame`), the change of a frame's attributes (`SetFrameTargetSnapshotParams`) | the flags of the parent page |
| a new window (`CreateAuxiliaryWebView`) | the flags of the page that opens it, unless they let popups leave the sandbox (`allow-popups-to-escape-sandbox`). The window keeps them for every later load |

A process that states fewer flags is not refused the message: the missing flags are added, and the refusal of the statement is counted against the process and logged like any other. An honest process states at least these flags, because the page's active sandboxing flags hold those it was made with.

**What the first process does not know:** the flags that a page gets from its own answer (`Content-Security-Policy: sandbox`), and what a frame's `sandbox` attribute says. Those are still the content process's to say.

**Tests:** `test_a_process_cannot_state_fewer_sandboxing_flags` (`components/servo/tests/multiprocess.rs`) loads a sandboxed frame once as it is and once after `ServoTestUtils.stateNoSandboxingFlags()`, which is built with the `testbinding` feature and which a page sees only with the `dom_servo_helpers_enabled` preference (off by default). It gives a page nothing that a process that was taken over does not have: the first process adds the flags all the same.
