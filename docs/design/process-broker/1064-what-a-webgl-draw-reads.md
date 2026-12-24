<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 34: what a WebGL draw reads (#1064)

A draw reads vertices, indices and uniform blocks from buffers. WebGL says when that is an error: the draw then gives `INVALID_OPERATION` and draws nothing. This page says who checks what.

## The rules

| What a draw reads | The rule | The script | The WebGL thread |
| --- | --- | --- | --- |
| A uniform block (WebGL 2) | A buffer is bound where the block reads (`uniformBlockBinding`), and the range that is bound holds the whole block. The length of the buffer at the time of the draw counts | Checks it and gives the error | Checks it |
| Vertices of `drawArrays` and `drawArraysInstanced` | Every attribute that the program reads has them, each column of a matrix and each step of the instances too | Checks it and gives the error | Checks it |
| Indices | They lie in the index buffer, on a multiple of their size | Checks it and gives the error | Checks it |
| Vertices of an indexed draw | The highest index is a vertex of every such attribute, and not above `MAX_ELEMENT_INDEX` | Checks the instances only | Checks it. `getError` asks the thread |
| The program | It is linked. After a link that failed, the program in use draws nothing | Checks it and gives the error | Checks it |

The restart index (255, 65,535 or 4,294,967,295, by the type of the indices) names no vertex in WebGL 2, where it always starts a new primitive. In WebGL 1 it is an index like the others.

`bindBufferBase` and `bindBufferRange` give the errors of OpenGL ES 3.0: a target without indexed buffers, an index that is too high, a size of 0 or less, a negative offset, an offset that is not aligned, and, for transform feedback, an offset or a size that is no multiple of 4 and any binding while it is active. A range that goes beyond the buffer is **no** error there. The buffer may get another length before the draw, so the draw is where it is checked.

## How the thread knows

`DrawState` (`components/webgl/draws.rs`) keeps for each context how long every buffer is, what is bound where, the attributes of every vertex array, and what each program reads. Three things keep it true:

* **A buffer has a number of the thread's own**, which is not used twice. GL uses the name of a deleted buffer again.
* **A buffer holds indices or other data, never both**, as WebGL has it. So indices change only through `BufferData`, `BufferSubData` and `CopyBufferSubData`, and the thread's copy of them is what GL has.
* **A command that GL refuses changes nothing here.** It is not passed on, or GL is asked whether it took it.

This replaces the questions that the thread asked GL before each draw (section 4.1i of [the broker's page](../process-broker.md)).

## Why a check of the indices and not a context for robust access

The issue left the choice open. A context for robust access lets the driver deal with a vertex that is not in the buffer.

* **The result is the same everywhere.** With robust access a driver may leave the draw out, or read zeros, or read another place of the same buffer. A page sees `INVALID_OPERATION` with the check, whatever the driver.
* **It can be tested.** The rule is asked in a test with the software renderer, and holds for the drivers that we do not have.
* **It is needed for the uniform blocks in any case**, where WebGL asks for the error.

What it costs is a copy of every index buffer in the memory of the first process, and a pass over the indices of a draw. The highest index of a range is remembered until the buffer changes, for at most 1,024 ranges of each buffer.

An error of the thread is not known to the script at once. `getError` asks for it, only after an indexed draw. If the script has an error of its own as well, that one is told first and the thread's next.

## The cost

Not measured yet.

## Tests

The rules of the thread are tested in `components/webgl/webgl_thread.rs` (on Mesa's software renderer, Linux) and `components/webgl/draws.rs`; what a page sees, in `components/servo/tests/webgl.rs`.

The list of what was taken out is not here yet.

## Conformance tests

Not compared yet.
