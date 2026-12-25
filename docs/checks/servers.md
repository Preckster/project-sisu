<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The servers that a check starts

A check that starts a small server of its own does not guess how long the server takes to start (issue [#833](https://github.com/preck-dev/project-sisu/issues/833)). After each start, `python3 etc/ci/wait_for_server.py URL` asks for a page until the answer has status 200, for at most 30 seconds, and otherwise ends with status 1, the address and the last error. The Style check runs its `--self-test`: a server that starts late is waited for, and no server is an error. It is used in:

- `build-windows.yml`, the step "Read the window through UI Automation (uia-dump)": the servers on ports 8733, 8732 and 8731;
- `build-linux.yml`, the step "No network call but the page's own while a notification is shown (strace)": port 8731;
- `docs/design/boa-swap/pictures/check-page.sh`, for a page given as `http:`, on a free port (both workflows).

`etc/ci/performance/test_all.sh`, which came from Servo and which no workflow runs, starts a server and does not wait; it is not changed.

The first two steps print what their server wrote (`http.server` writes a line for each request) when they end, passed or not. They also set `PRECK_PRINT_LOAD_ERRORS`, with which `preck-shell` writes `preck-shell: a page could not be loaded: REASON` on standard error, `REASON` being the engine's own words. Without it the window writes nothing of the kind, because those words may name what a person tried to open. On Windows the case `failed` shows the line in every run.
