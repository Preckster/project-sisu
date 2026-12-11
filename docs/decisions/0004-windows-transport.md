<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# 0004: The Windows transport: a fork of ipc-channel that passes handles through the first process

- **Status:** proposed; it becomes the decision when its pull request is merged
- **Date:** 11 December 2026
- **Issue:** [#91](https://github.com/Preckster/project-sisu/issues/91)
- **Builds on:** [the process split](../design/process-split.md), section 4 (gap G8) and section 6 (step 7); [the process launcher](../design/process-launch.md); [0003](0003-boa-and-wasmtime.md), whose way of carrying a fork is used again here
- **Used by:** #96 (the Windows lockdown)

A content process is to run with almost no permissions. On Windows, the crate that carries every message between the engine's processes, `ipc-channel`, needs each process to be able to open another one, with a right that amounts to full control of it. This record says what is done about that, what else could have been done, and what the choice costs.

## The decision in brief

- **`ipc-channel` is taken from a fork of ours**, `https://github.com/Preckster/ipc-channel`, pinned by the full id of one commit, as [0003](0003-boa-and-wasmtime.md) takes Boa. The fork is ipc-channel 0.23.1, the version this tree already had, with one change that matters: the topic `broker-handles`.
- **A handle inside a message travels as a ticket.** The first process keeps the handles of messages that are on their way. A content process asks the first process, over a pipe that it inherited, to take a handle from it or to give it one. The first process copies the handle out of or into the content process, with the process handle that it has from having started it. **No process opens another, and nothing in the crate calls `OpenProcess`.**
- **A child's first channel is a handle that it inherits.** `preck/process` makes the channel before it starts the child, and the child finds the handle's number on its command line. The child looks up no name.
- **A test token, not a lockdown.** With `--sandbox`, a content process on Windows now runs at low integrity, and the first process labels itself so that a process of a lower level cannot open it with any right. It is there so that a test can show the transport working without a handle to the first process. The lockdown itself is #96.
- **A check keeps it so.** `etc/ci/check_no_openprocess.py`, a step of the `Dependencies` check, fails when the word `OpenProcess` appears in the source of the workspace or of a crate it depends on for Windows, outside a short list of places with a reason each.
- **One fault is known and not yet fixed.** A thread that sends a large message to a process that ends before taking it can stay in `send` for ever, because the first process still holds a handle that keeps the message's channel open. [Section 6](#6-what-it-does-not-do) says when, and how 0.23.1 compares. It is the first work to follow this record.
- **Nothing is offered to, asked of or reported to the ipc-channel project.** Whether that ever changes is the owner's decision, as in [0003](0003-boa-and-wasmtime.md#what-is-offered-upstream).

## 1. The problem

A channel end or a piece of shared memory inside a message is a handle, and a handle means something only in the process that holds it. ipc-channel 0.23.1 solves that from the sender's side (`src/platform/windows/mod.rs`; the line numbers are those of the published crate):

- **To send**, a process finds out which process made the pipe, opens it with `OpenProcess(PROCESS_DUP_HANDLE, …)` (line 1349), and copies its handles into it. The message carries the numbers that the handles have there, and that process's id.
- **To receive**, a process opens the process that the message names (line 273) and copies each handle out of it (lines 264 to 326).

So a content process that sends a channel to the first process must be able to open the first process with `PROCESS_DUP_HANDLE`. Microsoft's documentation says what that right is worth: "if process A has a handle to process B with PROCESS_DUP_HANDLE access, it can duplicate the pseudo handle for process B. This creates a handle that has maximum access to process B."[1] A content process that can do that to the process that holds the network, the cookies and the files is not confined by anything else we put round it. That is gap G8 of [the process split](../design/process-split.md#4-what-the-sandbox-design-needs-that-is-missing).

The same code has a second weakness, which the design did not list: **a message names handles by their numbers in the receiving process.** A process that can write to a channel can therefore put any number into a message, and the receiver treats it as a handle of its own. The ipc-channel project has an open issue about this code that says so in passing ("the receiver trusts `target_process_id` and the handle values from the message"[2]).

The first channel is the third part of G8. A child found the process that started it by the **name** of a pipe, given on its command line. A process that is locked down may not be allowed to open a pipe by name, and a name is something that another process can try as well.

## 2. The options

| | Option | What it would take | Verdict |
| --- | --- | --- | --- |
| A | **A fork of `ipc-channel` in which handles pass through the first process.** | A change to one back end of one crate: 259 lines added and 201 removed in five of ipc-channel's files, and two new source files (709 lines). Servo's code does not change, because the crate's interface stays as it is. One more fork to carry. | **Chosen.** |
| B | **Another transport for the process boundary on Windows**, written by us or taken from another crate. | `ipc-channel` is not one call that can be swapped. 14 packages of this workspace depend on it; 22 of Servo's source files name it directly, and 216 more use the wrapper that Servo is moving to (`components/shared/base/generic_channel`, 2,479 lines), which is itself built on `ipc-channel`'s senders, receivers, shared memory, receiver sets and router. Messages carry channels inside them through `serde`, which is a property of the crate and not of the pipe under it. A new transport would have to offer all of that again, and every monthly merge of Servo would then meet our version of each of those files. | Rejected: the same work as A inside the transport, plus a rewrite of how Servo uses it, plus the cost of that rewrite at every merge. |
| C | **Keep `ipc-channel` as it is, and let a content process keep the one right it needs**, or give it a handle to the first process when it starts. | Nothing now. | Rejected. It is the gap itself. A handle to the first process with `PROCESS_DUP_HANDLE` is, by Microsoft's account, maximum access to it.[1] |
| D | **The changed crate as a copy inside this repository**, used through `[patch.crates-io]`. | The same change as A, without a second repository. | Rejected. Another project's files, with their own licences, would sit among ours without their history, and the difference from the original would no longer be one `git diff`. [0003](0003-boa-and-wasmtime.md) settled this for Boa, and one way of carrying foreign code is easier to keep right than two. |
| E | **Wait for the ipc-channel project to change it.** | Nothing now. | Rejected. Nobody there has proposed it. Searches of its issues and pull requests for `OpenProcess` and `PROCESS_DUP_HANDLE` on 11 December 2026 found two open issues about this code, neither about the right itself: one about processes in different window sessions,[3] and one about a handle that the receiver leaks for each handle it receives,[2] with a pull request that keeps the design. We ask for nothing there ([0001](0001-servo-fork-layout.md), and the brief above), so waiting has no end. |

Option A changes the least and leaves Servo's code alone. Its cost is the fork, and [section 5](#5-what-the-fork-costs) counts it.

## 3. How it works

### In the fork: tickets

The new code is `src/platform/windows/broker.rs` in the fork. Its rules:

- **One process is the first process.** It keeps a table from tickets to handles. A process that nobody has told otherwise is its own first process, so a program with one process, and the engine in its single-process mode, work as before.
- **A child** is a process that the first process started and gave one end of a **control pipe**. The child passes that handle to `broker::enter_child` before it does anything else with the crate. The first process keeps a handle to the child's process with the right to duplicate handles and no other; it makes it from the handle that starting the child returned, so it opens nothing either.
- **To send handles, a process deposits them.** The first process puts them into its table. A child asks over its control pipe, and the first process copies the handles out of the child. Either way the answer is one ticket for each handle, and the message carries the tickets.
- **To receive, a process redeems the tickets.** The first process takes the handles out of its table. A child asks over its control pipe, and the first process moves the handles into the child and answers with their numbers there.
- **A ticket is 122 random bits** from the system's generator (a version 4 UUID), and it can be redeemed once.

What follows from this:

- **A content process needs no right over any other process.** It reads and writes pipes that it was given.
- **A message no longer names a handle by its number in the receiver.** A ticket that the first process did not give out is refused. A child can only deposit handles of its own: the first process copies them out of the child's process, and it refuses the numbers that Windows reads as "the process itself" and "the thread itself".
- **Two content processes can pass handles to each other** without either knowing the other: the first process copies the handle out of one and into the other.
- **A message keeps its meaning when its channel moves.** In 0.23.1 a message that waited in a channel while the receiving end was sent to another process held numbers that were valid somewhere else; ipc-channel's own test of that case, `cross_process_two_step_transfer_spawn`, is skipped on Windows. A ticket is redeemed by whoever reads the message, wherever that is, and the test runs in the fork.
- **The handle that 0.23.1 leaks for every handle received**[2] is not leaked: a handle is moved, and the code that copied it a second time is gone. This follows from reading the code; this change did not measure it.
- **A message whose handles cannot be had is an error** that the receiver sees, and the channel stays usable. In 0.23.1 a list of handles that could not be read was a panic, and handles that could not be copied were dropped without a word.

### In `preck/process`: the first channel is inherited

`Launcher::spawn` used to make a meeting point with a name and pass the name to the child. On Windows it now makes two things before it starts the child, in `preck/process/src/first_channel.rs`:

1. a control pipe (`broker::ChildLink`), and
2. the channel on which the child will speak first, whose sending end it turns into a plain handle.

The child's end of each is marked inheritable for the moment of the start and no longer, one start at a time. The command line of the child carries the two numbers: `--content-process inherited:<control>,<first channel>`. The child checks that each number is an open pipe, enters the control pipe, and speaks. When the child exists, the launcher starts serving its control pipe; when the child ends, the first channel closes, because the child held its only sending end, and the launcher sees that at once.

On the other systems nothing changes: the token is still the name of a connection. `preck/process` hides the difference, and the engine, which calls `Launcher::spawn` and `preck_process::enter`, is the same on both.

### The test token

`WindowsTestToken` in `preck/process/src/windows.rs` is the `Lockdown` that the build has for Windows. **It is a test tool and not a security boundary.**

- `prepare`, in the first process: the first process puts a label on itself (below), and the child is started suspended. A first process that itself runs at low integrity fails the start, because the token would mean nothing there.
- `adopt`: the launcher lowers the integrity level of the child's token to low, reads it back, and only then lets the child's first thread run. The child never runs a single instruction under the first process's token.
- `enter`, in the child: the child reads the level of its own token and refuses to go on if it is not low.

Windows refuses a process at low integrity every right that writes to a process of a higher level, and `PROCESS_DUP_HANDLE` is one of them. The first process runs at medium integrity, or at high integrity when an administrator started it, as on the runners of our checks.

**Low integrity alone leaves three rights.** The first run of the test on Windows had the child ask for one right after another on the first process. Windows refused it the rights that write and the rights that read, and it opened the first process with `PROCESS_TERMINATE`, `SYNCHRONIZE` and `PROCESS_QUERY_LIMITED_INFORMATION`: a content process could have ended the browser. Those three are what the label that Windows gives a process leaves to a lower level. So the first process now sets its own label to refuse them too (`SYSTEM_MANDATORY_LABEL_NO_EXECUTE_UP`, beside the two that are there by default), which a process may do to itself without any privilege. With that, the test requires every right to be refused: the child cannot open the first process at all.

That is all the token does. A process at low integrity can still read most of what its user can read, and nothing here keeps it from a process of its own level, another content process for one.

`--sandbox` on Windows therefore now starts content processes, where before this change it refused to start any.

## 4. The fork

Everything that [0003](0003-boa-and-wasmtime.md#2-boa) says about how the fork of Boa is kept holds for this one. In short, with the names of this fork:

- **The repository** is `https://github.com/Preckster/ipc-channel`, public, so that Cargo fetches it without credentials. It is not a GitHub fork of `servo/ipc-channel`, so nothing done there shows up in that project's network. Its `PRECK.md` says what it is and lists the topics.
- **The branch** is `preck-0.23.1`, the default branch, cut from the commit that published ipc-channel 0.23.1 (`7448f0ef5cf2754043518f40eacdc9c3eb00c728`). It only moves forward. No branch named `main` is pushed there.
- **The topics**, one commit each:

  | Topic | What it does |
  | --- | --- |
  | `github` | Removes ipc-channel's `.github` directory, so that its workflow does not run in our repository. |
  | `preck` | Adds `PRECK.md` and a notice in `README.md`. |
  | `lock` | Adds a `Cargo.lock`, so that the fork's tests build the same crates every time they run in our checks ([section 5](#5-what-the-fork-costs)). It has no effect on this workspace, which has its own. |
  | `broker-handles` | [Section 3](#in-the-fork-tickets). Windows only. |

- **The pin** in the root `Cargo.toml` is the full id of the commit of `broker-handles`, `4db1d3d7d6cf6491d2ad84bd47eb0bd035c7c321`. `deny.toml` allows that one address as a Git source, beside those of our other forks.
- **A change to the fork** goes through a pull request in the fork, and then a pull request here moves the pin and does nothing else ([0003, section 4](0003-boa-and-wasmtime.md#4-who-may-move-a-pin-and-how)). For this fork the evidence of a move is: the pull request in the fork; the fork's tests passing on Linux, and on Windows in our `Windows build and test` check; and the smoke test with `--sandbox` passing there.
- **Why 0.23.1 and not 0.23.2.** The ipc-channel project published 0.23.2 on 5 December 2026. This tree had 0.23.1, and nobody moves a pin in passing. Moving to 0.23.2 is a change of its own: a branch `preck-0.23.2`, the topics applied again, and a pull request here.

## 5. What the fork costs

**Carrying it.** The difference from ipc-channel in its own files is 259 lines added and 201 removed, in five files: `src/platform/windows/mod.rs` (how handles are sent and received), `src/test.rs` (the helper that starts the test processes, which on Windows now gives them a control pipe), and 20 lines in three others. A sixth file of ipc-channel, `src/platform/windows/tests.rs`, held its Windows tests of the code that is gone; it is replaced whole by tests of the new code (411 lines out, 338 in). The rest is new files. In the twelve months before this record the ipc-channel project made 23 commits up to 0.23.1, six of which touched `src/platform/windows`, and it published five versions in 2026: 0.21.0 in February, 0.22.0 in April, 0.23.0 in September, 0.23.1 in October and 0.23.2 in December. Each release that Servo takes means one new branch and one topic to apply again; a release that rewrites how the Windows back end sends handles would mean writing the topic again.

**The monthly merge of Servo depends on it.** This is the cost that is new. When Servo moves to a newer `ipc-channel`, the merge meets our line in the root `Cargo.toml`, and it cannot build until the fork has a branch for that version. Whoever makes the merge checks the version of `ipc-channel` first, as they check `icu_capi` for Boa.

**It has no checks of its own.** The fork's first commit removes ipc-channel's workflow, and Actions are to be switched off in its settings, as in Boa's (a step for the orchestrator: a worker cannot change a repository's settings). The Windows back end can be tested on Windows only, and our build container is Linux. So the `Windows build and test` check here fetches the pinned commit of the fork and runs its tests (`cargo test --locked`, in a checkout beside ours). That is a step that every pull request pays for.

**At run time,** a message with handles that a content process sends or receives costs one exchange on its control pipe, where before it cost opening a process. A message without handles costs what it did. In the first process a handle goes into a table and out again. One figure, from the test in which a child under the token sends the first process 500 messages of each kind, in a debug build on a `windows-2022` runner of our checks: the child took 2.5 microseconds to send a message without a handle and 66.6 microseconds to send one with the sending end of a channel in it; a second run gave 2.2 and 56.0, and a third 4.2 and 97.4. Those are three runs on three runners and not a benchmark, and the test prints the figures and requires nothing of them. The same message with 0.23.1 was not measured, so the figure says what a handle costs now and not whether that is more or less than before.

**Windows is now different from the other systems in how a child gets its first channel,** which is one more thing to keep in mind when reading `preck/process`. The difference is in one file.

## 6. What it does not do

- **It is not a lockdown.** The test token keeps a content process from the first process and from nothing else: not from the user's files, and not from another content process. #96 is the lockdown.
- **A handle whose message is never received stays open in the first process** until that process ends. In 0.23.1 such handles stayed in the process that had made the pipe, which was often a content process that ended sooner. Nothing counts or limits what a child deposits.
- **Because of that, sending a large message to a process that never takes it can block for ever.** A message of more than about 64 KiB goes through a channel of its own, and `send` can only finish once the receiver reads from that channel. The reading end of that channel waits in the first process's table. If the receiver ends before it has taken the message, or never receives, the reading end stays open there, the channel never breaks, and the thread that sends stays in `send`. This was seen on a runner and not only reasoned. In a version of the fork that was broken on purpose, so that a child could not take its handles, the test in which the first process sends that child 300,000 bytes did not end in 200 seconds; the same broken version with a small message in place of the large one failed after the 60 seconds that the test waits. The two differ only in that `send`. In 0.23.1, read from its code and not run, the same happens when the channel was made by a process that outlives the receiver, the first process for one, and does not happen when the receiver made the channel: then the handle ended with the receiver and `send` returned an error. So for channels that a content process makes, this change turns an error into a thread that hangs when that content process dies at the wrong moment. It is the first thing to do after this record, and it belongs with what happens when a content process dies (G11 of [process-split.md](../design/process-split.md)): the first process knows when a child has ended, and has to drop what waits in the table for a channel that no longer has a reader.
- **The first process does not look at what kind of object a child deposits.**
- **Only a first process and its children pass handles.** A process that was not started through the launcher can still exchange messages without handles with any of them. Nothing in the engine starts a process any other way.
- **A channel is still a named pipe underneath**, made and connected at once by the process that calls `ipc::channel()`. A content process makes channels of its own, so #96 has to allow that or move it to the first process.
- **A child inherits every handle of the first process that is inheritable at the moment it starts**, not only the two it is meant to get. Rust's standard library makes its own handles non-inheritable, and the launcher marks the two for one start at a time; a library that makes inheritable handles of its own would leak them into every child. Giving a child an exact list needs a call that Rust's `Command` does not offer in a stable release. This is for #96 as well.
- **The first process still trusts the framing of a message from a content process**: its lengths, and the size of a large message. The ipc-channel project has an open report about that on Linux.[4] It is not this gap and is not changed here.

## 7. The check for `OpenProcess`

`python3 etc/ci/check_no_openprocess.py`, a step of the `Dependencies` check. It asks Cargo for the crates that the workspace's members depend on for `x86_64-pc-windows-msvc` through ordinary dependencies, reads every `.rs` file of those crates and of the workspace's own, and looks for the word `OpenProcess` (and `NtOpenProcess` and `ZwOpenProcess`, the system call under it) outside comments. Every place has to be covered by a line of `etc/ci/openprocess_allowed.txt`, which gives the crate, the files and the reason why a content process cannot reach a call from there. It fails on a place that no line covers, and on a line that covers nothing any more.

What it is and is not:

- **It errs on the side of failing.** It reads crates that only the first process uses, and declarations as well as calls. A line in the list is the place where someone has to say why a use is not a call that a content process reaches.
- **It reads Rust only.** The C and C++ code that is built into servoshell (SpiderMonkey above all) and the libraries that it loads are not read. For the code that is built in there is a second check, a step of `Windows build and test`: it reads the import table of the `servoshell.exe` that was just built and fails when the function is in it. When this record was written the program imported from 48 libraries and did not import the function. The libraries that the program loads are listed by that step and not judged: two of the libraries beside the program, `gio-2.0-0.dll` and `libwinpthread-1.dll`, which come with GStreamer, import `OpenProcess`. Whether a content process loads them, and what a call from them is to meet there, is for #96.
- **It reads source and not the program.** A function that is looked up by its name at run time, in a string that does not contain the word, would pass.

`docs/checks.md` says how to run it and how to read a failure.

## Rejected in the design of the chosen option

- **A handle to the first process in each child, with the right to duplicate handles only.** It would keep ipc-channel's design and move only who opens whom. It is option C by another road.
- **A ticket that is the handle's number in the first process.** Shorter, and it needs no table. But a number can be guessed, and a child could then redeem a handle that was never sent to it.
- **Passing handles through the first process for the children only, and keeping 0.23.1's way inside one process.** Two ways to do one thing, and the old one is the one with the leak.
- **Setting the integrity level in the child, at the start of `enter`.** The child would then run its first instructions under the first process's token, and a lockdown that a process puts on itself is weaker than one that is on it from the start. The Windows lockdown of #96 will be put on from outside, and the test token goes the same way.

## Sources

1. Microsoft Learn, "Process Security and Access Rights", <https://learn.microsoft.com/en-us/windows/win32/procthread/process-security-and-access-rights>, as quoted in [the process split](../design/process-split.md), source [5].
2. ipc-channel, issue 461, "Windows: receiver leaks one handle per received shm region / channel end", open, <https://github.com/servo/ipc-channel/issues/461>, and its pull request 462, open, <https://github.com/servo/ipc-channel/pull/462>. Read on 11 December 2026.
3. ipc-channel, issue 425, "Support for process in different window sessions", open, <https://github.com/servo/ipc-channel/issues/425>. Read on 11 December 2026.
4. ipc-channel, issue 457, "remote-peer can trigger UB/panic in ipc-channel", open, <https://github.com/servo/ipc-channel/issues/457>. Read on 11 December 2026.
