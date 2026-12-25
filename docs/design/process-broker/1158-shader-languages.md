<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 34: which shader sources reach the driver (#1158)

WebGL 1 has the shader language GLSL ES 1.00, and WebGL 2 has 3.00 as well. ANGLE checks a page's shader and translates it into what the driver takes. At first the script alone did this, and the WebGL thread took a translation only if its version, its extensions and its other lines with a `#` were ones that ANGLE writes. **Since #1216 the thread translates the page's own source itself** ([how, and why](1216-shaders-translated-by-the-thread.md)), and has no such check any more. This page keeps what still holds: the versions, the kinds of shader and the rules for draws.

## The versions

| Context | Driver | First line of the translation |
| --- | --- | --- |
| WebGL 1 | Desktop GL | None (1.10), or `#version 120` |
| WebGL 1 | OpenGL ES | None (1.00) |
| WebGL 2 | Desktop GL | `#version 150` or `#version 330` |
| WebGL 2 | OpenGL ES | None (1.00), or `#version 300 es` |

**ANGLE is asked for GLSL 3.30 at most.** Before #1158 it was the version of the driver, up to 4.50. Version 3.30 is the first that has all of GLSL ES 3.00, and every later desktop GL takes it. A driver with less gets 1.50, as before.

**What that costs:** `invariant` and `centroid` in a shader of GLSL ES 3.00 have no effect on desktop GL any more. GLSL ES 3.00 allows `invariant` in the vertex shader only, and desktop GL before 4.20 links only if both shaders have it. So ANGLE leaves both words out, with an option that it has for this difference and that was on for macOS already. A page that draws the same shape with two programs and counts on equal depths (`invariant gl_Position`) may see small faults. Version 4.20 would keep the words, but it also lets a shader write into images and counters, which WebGL does not have.

## The kinds of shader

The thread makes vertex and fragment shaders only. Desktop GL has more kinds, geometry shaders for example; WebGL has none of them.

## The restart index on an older desktop GL

In WebGL 2 the highest number of the type of the indices always starts a new primitive. Desktop GL has a switch for that since 4.3. An older one (macOS has 4.1) has a restart at one number that it is told, whatever the type of the indices. Until now a draw with a restart index was refused there, unless its buffers held that vertex.

Now the thread sets the number before each draw that has a restart index among its indices, and switches the restart off for every other draw. So 255 cuts nothing among indices of 16 bits. If the driver has neither, the draw is refused as before.

## The types of the attributes

A draw whose attributes have another base type than the program (`ATTRIBUTE_TYPE_MATCH` in the specification) gave `INVALID_OPERATION` and was made all the same. It is not made any more, and every column of a matrix is looked at, not the first alone. This is a rule of the script only.

## Tests

* `components/webgl/webgl_thread.rs` (Mesa's software renderer, Linux): a geometry shader is not made; the restart by number, for the three types of indices. The software renderer has the switch of 4.3, so the test turns it off. No driver without it was tried.
* `components/servo/tests/webgl.rs`: a page draws with shaders of both languages; the types of the attributes, for the five draws; varyings with `invariant` and `centroid` are linked.

Taken out once, and a test failed each time:

* **Restart by number:** all of it; setting the number; switching it on; switching it off for a draw without indices.
* **Script:** the draw goes on after a mismatch of types; only the first column of a matrix; the version of the driver instead of 3.30.

## Conformance tests

Compared with the change and without it: 13 folders of the WebGL conformance tests, 586 pages and about 33,000 results, with Mesa's software renderer.

* **One loss, mended afterwards:** three results of `conformance2/glsl3/valid-invariant.html`, whose programs were not linked in version 3.30. That is why the script now leaves out `invariant`. A test in `components/servo/tests/webgl.rs` links the same three kinds of program.
* **The only other difference:** `conformance/extensions/oes-texture-half-float-with-canvas.html` ran out of time without the change, and passed with it.
