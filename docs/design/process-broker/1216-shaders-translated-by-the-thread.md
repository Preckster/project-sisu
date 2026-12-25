<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 34: the WebGL thread translates the shaders itself (#1216)

A page writes its shaders in the languages of WebGL. ANGLE translates them for the driver, and makes them safe on the way: an index stays inside its array, and a variable has a value before it is read. A driver promises neither.

Before, the script did this in the content process and sent the translation. The WebGL thread looked at the lines with a `#` only ([#1158](1158-shader-languages.md)), so it relied on the sender for the rest.

**Now the script sends the page's own source, and the thread translates it.** The driver gets nothing that ANGLE did not write in the first process. A source that is not valid in the languages of WebGL is refused, whoever sends it.

## How it works

* **One translation, made in two places** (`components/shared/canvas/shader_translation.rs`). The script still translates each shader, because the page may ask at once whether it is valid and what its log says. It keeps those two answers and drops the translation. Both sides run the same code with the same options, so they agree.
* **What the thread knows by itself** (`components/webgl/shaders.rs`): the version of WebGL, the limits and the shader language of the driver, and whether a shader is a vertex or a fragment shader. None of this comes with the command.
* **What the sender says:** the source, and which of the three extensions of WebGL 1 that add words to the language are enabled. A false answer gives the shader words that WebGL has, and no way round ANGLE.
* **A refused source** is not compiled. The script is not told: it sends a source only after it has found it valid.
* **The check of the lines with a `#` is gone.** ANGLE refuses every other version and every unknown extension itself, and the text that it writes needs no check.
* **The stack of the thread** is as large as the script's (8 MiB, not 2 MiB). ANGLE calls itself for the parts of a shader. The script translates a page's shader first, so one that is too deep fails there and not in the thread that all pages share.

## The choice

| | The thread translates | The thread checks the translated text | The driver's robust mode |
| --- | --- | --- | --- |
| What it covers | Everything that ANGLE does | Only what the check can recognize | Reads from buffers. Not an index into an array of the shader, nor a variable without a value |
| What it needs | The source instead of the translation | A second reader for GLSL, in five versions, that proves that each index is limited and each variable set. ANGLE cannot read its own output for desktop GL | An extension that not every driver has. A context without it would have to be refused |
| Cost for a page | A second translation of each shader, in the thread | A reading of each translation, which is longer than the source | None for each shader. Each access can cost time |

The figures speak for the first one.

## What it costs

Measured with an optimised build on a machine with 32 cores, with other work beside it, and with Mesa's software renderer, whose cache of finished shaders was off:

| | Shaders | Translation, all | Translation, one shader (middle, longest) | The driver, all |
| --- | --- | --- | --- | --- |
| A page of three.js r188 with 64 programs: 16 materials, lights, shadows, fog | 128, of 34 KB on average | 0.44 s | 1.7 ms, 14 ms | 1.4 s to compile and link |
| The shaders of the conformance tests | 1,139, of less than 1 KB | 0.31 s | 0.2 ms, 3.4 ms | 0.46 s to compile |

* **The thread does this work in addition**, before each compile. For the page of three.js that is 3.4 ms for each shader, and less than a third of what the driver takes there.
* **The page does not wait longer for its answers about a shader.** They still come from the script. It waits for the thread when it links a program, as before.
* **The other pages wait too**, because they share the thread, as they already do for the driver's compiler.
* The command carries the page's source instead of the translation. For three.js it is four times as long, because of its comments and of functions that the shader does not use.

## What is left

* **ANGLE now reads a page's source in the first process.** It is a large program in C++, and a fault in it would be a fault there. Before, the compiler of the graphics driver read what a content process sent in the same place, with only the lines with a `#` checked. It is as large, differs on each computer, and was not made for hostile input. Now it reads only what ANGLE wrote.
* **A source can still keep the thread busy, or end it**, as with the driver's compiler before. The thread is every page's. The remedy for both points is a process of its own for WebGL.
* **What a driver makes of ANGLE's text** is up to the driver.

## Tests

* `components/webgl/shaders.rs`: both languages, for every kind of driver; sources of other versions and with other words, which are refused; the protections in the translation; the three extensions; a source of the wrong kind; shaders that are gone.
* `components/webgl/webgl_thread.rs` (Mesa's software renderer, Linux): sources that the driver would take and the thread refuses; the driver gets the translation of the thread.
* `components/servo/tests/webgl.rs`: a page draws with shaders of both languages, and with each of the three extensions.

Taken out once, and a test failed each time:

* **The protections:** the limit for an index; a first value for a local variable, for an output and for `gl_Position`.
* **What the shader is translated for:** version 4.30 instead of 3.30; 3.30 for a driver that has less; the kind of the shader; each of the three extensions.
* **The thread:** the sender's text goes to the driver; shaders that are gone are kept, or all are forgotten.
* **The script:** it sends its translation instead of the source; it does not say which extensions are enabled.

## Conformance tests

891 pages of WebGL 1 and 2, in an optimised build with Mesa's software renderer, without the change and with it. All of the 46,889 results are the same, but for those of two pages:

* **`out-of-bounds-uniform-array-access.html` ran out of time with the change.** It needs 9.3 of its 10 seconds without the change, for thousands of draws with one program. Repeated ten times each on a machine with other work, it passed every time with the change and ran out of time every time without it, so the load of the machine decides.
* **`vertex-array-object-and-disabled-attributes.html`** (WebGL 2): the browser stopped answering before the page's script wrote its first line, and so before its first shader. It passed in ten repeats with the change. The cause is not known.
