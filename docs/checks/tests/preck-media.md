<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Tests of `preck-media`

The `cargo test` steps of this crate in the two build workflows, one row for each command, in alphabetical order of the command. The rules of these tables: [Tests of each crate](../../checks.md#tests-of-each-crate).

| Command | Runs on | What it is |
| --- | --- | --- |
| `cargo test -p preck-media` | Linux | The protocol between a content process and its media process and both ends of it (issue #460, section 8.4 of [`design/process-broker/454-media-process.md`](../../design/process-broker/454-media-process.md)), with a pretended player and no media library: a clip plays from start to end over the real channel; each end refuses what the other may not send (one test for each limit); a frame block is not written before it is done with; a media process that ends or stops answering gives every player an error, and so does a panic of the thread that reads it or a frame in a block that can still be shrunk; what waits for a player is bounded; both ends sleep while there is nothing to do; a full player is not offered the bytes, `NeedData` is held back while bytes wait, and the frame that is drawn is not in the file that it came in. With the real player, the `test_media*` tests of `components/servo/tests/multiprocess/media_process.rs` (in `./mach test-unit`) play a clip, look for the media process's memory in the first process, end a clip at its duration with and without a media process, and measure idle wake-ups and a seek. `tests/starting.rs`: a backend that has its media process started when it is needed does so at the first player and again after one is lost, reports the lost one, gives an error where none can be started, and does not count the time of a start as time without an answer. `tests/sound.rs`: the pipe of the sound, with pretended devices: a flood neither makes the reader wait nor grows its memory; samples in pieces arrive unchanged; a writer that stops gives silence; a muted stream is silent; a device that is missing, goes and comes back; the players of one process are added up; the offset with a device of 200 ms latency. |
