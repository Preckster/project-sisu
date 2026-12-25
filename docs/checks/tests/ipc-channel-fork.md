<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Tests of ipc-channel (our fork)

The `cargo test` steps of this crate in the two build workflows, one row for each command, in alphabetical order of the command. The rules of these tables: [Tests of each crate](../../checks.md#tests-of-each-crate).

| Command | Runs on | What it is |
| --- | --- | --- |
| `cargo test --manifest-path ../ipc-channel-fork/Cargo.toml` | Windows | The tests of our fork of `ipc-channel`. More [below](#cargo-test---manifest-path-ipc-channel-forkcargotoml). |

## `cargo test --manifest-path ../ipc-channel-fork/Cargo.toml`

The tests of our fork of `ipc-channel` ([decision record 0004](../../decisions/0004-windows-transport.md), issue #91), in a checkout of the commit that the root `Cargo.toml` pins, which the step fetches into a directory beside the checkout.
The fork's repository runs no checks of its own, and its Windows back end, which passes every handle between the engine's processes through the first process, can be tested on Windows only: tickets that are given out and redeemed once, in the first process and through a control pipe;
numbers that are not handles refused;
a message whose handles cannot be had;
handles in both directions between a test process and a process that it starts;
and a first channel that a started process inherits.
Since issue #243 also: a large message (more than about 64 KiB) whose receiver is gone.
Each of those four tests runs again in a process of its own and prints what it measured: the first process sends such a message to a process that it started, which holds the receiving end, reads nothing and is then killed, and `send`, which waited until then, returns an error within 5 seconds of the kill (it asks every tenth of a second);
with a limit of 3 seconds set, `send` to a process that is there and never reads returns a time-out error;
a started process whose large message the first process drops unread gets the error too;
and the same in one process.
In each, the handles that the message was to take with it are out of the first process's table afterwards, and a channel end among them is closed.
Since issue #272 also: a started process asks the first process for every channel that it makes ([decision record 0004, section 9](../../decisions/0004-windows-transport.md#9-a-child-asks-the-first-process-for-its-channels)).
Eight tests: the handles that come back from a request are the only ones to the channel's two ends, so that a send is an error once the receiving end is dropped, and the receiving end says that the channel has closed once the sending end is;
several channels of both kinds come from one request;
more than 64 in one request are refused and the next request is still answered;
a kind of channel that does not exist ends the service for that process;
a started process makes a channel, a channel for a message too large for one write among them, counts that it asked for each and made none itself, and the step prints what one costs beside one that the first process makes itself;
and a started process that holds one end of a channel that it asked for is killed, after which a small message to it is an error within 5 seconds, and a receiving end whose sender it held says that the channel has closed.
Since issue #772 also: what the first process sends to a child and the child does not redeem is counted for that child, in handles and in bytes of shared memory, refused beyond a bound, and closed when the child has ended (100 messages with shared memory each, to a child that redeems none);
a child whose control pipe another process holds leaves no thread behind (issue #718);
and a receiver in a set that cannot be read again ends alone (issue #800).
Since issue #816 also: a receiver that a set refuses ends alone, with a set and through the router.
Since issue #873 also: a set passes over completion packets that belong to none of its reads, reports a read that ended without a packet, reports the messages of different channels in the order in which they came, and can be dropped while such packets come.
ipc-channel's own tests run with them.
On Linux the fork's code is ipc-channel's, and whoever changes the fork runs its tests there before the pin moves.
