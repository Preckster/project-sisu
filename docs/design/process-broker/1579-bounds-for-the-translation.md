<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 34: what bounds the translation of a shader (#1579)

**Status:** proposed. Step 1 is built, steps 2 and 3 are not.

ANGLE translates each shader of a page twice: in the script, and in the WebGL thread, which all pages share ([#1216](1216-shaders-translated-by-the-thread.md)). A source has limits for its macros and its length. Some sources below them still take ANGLE too long, or too much memory. The goal:

* No source holds up the WebGL of other pages for more than about a second.
* The memory for one translation has a limit.
* three.js and the conformance shaders are translated as before.

## The decision

**A changed ANGLE that counts its own work and stops at a limit. The WebGL thread no longer waits for a translation. A process of its own for WebGL stays the goal for later, and this does not wait for it.**

| | Mend each slow place in ANGLE | ANGLE counts its work (chosen, with the worst places mended) | A process of its own for WebGL |
| --- | --- | --- | --- |
| Covers | The places that we know | Every place that counts. One that is forgotten is not covered | Every source: the process can be ended from outside |
| The build with one process | Yes | Yes | Not without a second process there |
| The script's own translation | Yes | Yes | No |
| Other pages while one shader is translated | Wait | Go on, with step 3 | Go on, if each page has its own process |
| What it needs | A fork of `mozangle` | The same fork, with more changes | Contexts, their pictures and the graphics driver in another process, with a lockdown for each system |

* **Why not only the known places:** measuring found slow places of several kinds, and nothing says that these are all.
* **Why a time limit is not enough:** the script has one now (step 1). It holds only while the script can be trusted. A content process that has been taken over sends the thread what it likes, so the thread needs a limit of its own. That one cannot be a clock: script and thread must agree on each source, and a clock can give two answers for the same source. A count cannot.
* **Why not the process now:** it is much larger, and it helps neither the build with one process nor the script. It is still the remedy for a fault inside ANGLE, which a count does not stop.

## The steps

1. **Two limits without a change to ANGLE (built).**
   * **The size of a variable.** One variable or uniform block may have 1 MiB, and a larger one is refused, in the script and in the thread. ANGLE has the same limit for variables that are no uniforms. An array of uniform blocks counts as one variable, so its blocks may have 1 MiB together. WebGL 2 promises a page 12 blocks of 16 KiB for a shader.
   * **What a page is told.** `MAX_UNIFORM_BLOCK_SIZE` is the driver's answer, but at most the same 1 MiB. It is the size of one block and says nothing about an array of them.
   * **The time in the script.** If a translation takes the script more than a second, the shader is refused with a line in its log, and the WebGL thread is not told of it. The thread runs the same translation, so it would take about as long there. What counts is the processor time of the script's own thread, so a busy computer does not refuse a shader. The longest shader that was measured on a page of three.js takes 14 ms.
   * **What the time limit is not for.** It does not hold against a content process that has been taken over, because the script alone looks at the clock. It protects the thread in a build where the script is trusted; step 2 has to come before the process split is the default. It also looks at the clock after the translation, so it does not protect the page's own script. And it is a limit for one shader: several pages at once can still keep the thread busy, until step 3.
2. **A changed ANGLE**, in a fork of `mozangle` with a pin, like our other forks.
   * The size of a type is computed before its elements are visited.
   * The known slow places are mended.
   * One counter for each translation: for memory, for each node that is visited or made, and for each step of a search. Above the limit, every walk through the shader ends and the source is refused with a line in its log.
   * The limits come from measuring: far above three.js and the conformance shaders, and below about a second.
   * The script keeps its time limit, for what does not count.
3. **The WebGL thread does not wait for ANGLE.** A second thread translates. Meanwhile the commands of that one context are kept in order and wait, and the thread serves the others.
   * Contexts take turns, with one translation at a time for each. So many slow shaders of one page delay the shaders of others by one translation for each turn, not by all of them.
   * What waits has a limit for each context and one for all together. A context that goes above it is lost, as WebGL allows. The thread never waits because a limit is reached.

## What stays open

* **A loop in ANGLE that does not count** is not limited. A test with random sources compares the count with the time, to find such loops.
* **The graphics driver** compiles what ANGLE wrote, in the WebGL thread. How long it takes is up to the driver. Step 2 also limits the length of that text.

## Tests of step 1

* `check_34_the_limit_for_the_size_of_a_variable` (`components/webgl/shaders.rs`): a uniform block of exactly 1 MiB is translated, one with an element more is refused.
* `check_34_a_page_is_told_no_larger_uniform_block_than_a_shader_may_have` (`components/webgl/webgl_limits.rs`).
* `check_34_a_shader_that_takes_the_script_too_long_is_not_sent` (`components/webgl/shaders.rs`): with a small limit there is a line in the log and no command for the thread. With a large one the same source is sent.
* `check_34_a_long_ordinary_shader_does_not_take_the_script_too_long`: a shader as long as the longest one of three.js, and one of twice the length, with the real limit.
* `check_34_the_time_that_a_thread_waits_does_not_count`.
* `test_a_shader_that_takes_too_long_to_translate_is_refused` (`components/servo/tests/webgl.rs`): a page with the real limit. It reads the line in the log, and draws afterwards.
