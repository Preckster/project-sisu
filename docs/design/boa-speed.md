<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Boa: script-heavy pages 100 times as fast

- **Issue:** [#561](https://github.com/Preckster/project-sisu/issues/561). The owner's goal, 22 December 2026: script-heavy pages load 100 times as fast on Boa as they did that day.
- **Builds on:** [`measurements/boa-vs-spidermonkey.md`](../measurements/boa-vs-spidermonkey.md), section 13 above all.
- **Tools:** [`measurements/boa-speed/`](../measurements/boa-speed/).

**In short.**

@@SHORT@@

## 1. The benchmark

### What is measured

The scripts of the 200 target sites were recorded once more on 22 December 2026 with `record_sites.py`; 193 sites gave scripts. The recording is 816.7 MB. It stays outside the repository, because the scripts are other people's work; [`frozen.tsv`](../measurements/boa-speed/frozen.tsv) holds the size and the SHA-256 sum of each one, and the benchmark refuses any other text.

**The frozen list is the 108 sites that take over a second on Boa.** They have 7,374 steps (scripts, and one step per site for the timers and listeners that the scripts left). 6,555 of them count: those that ran to their end on Boa and on SpiderMonkey with and without its compilers. The others run too, because later scripts can need them, and are not added up.

Three measures, each reported apart:

| Measure | What it is |
| --- | --- |
| First visit | the scripts of a site, once, in a new process |
| Later visit | the same scripts again in another new process. Boa keeps nothing between two processes today, so today this is a second first visit |
| Hot loops | the six kernels of [`kernels.js`](boa-swap/probe/bench/kernels.js) |

One command gives all of them for Boa and for SpiderMonkey with and without its compilers:

```sh
export PJM_BOA=/tmp/pjm-boa PJM_SPIDERMONKEY=/tmp/pjm-spidermonkey   # the two builds of preck-js-measure
python3 docs/measurements/boa-speed/bench.py run OUT docs/measurements/compatibility-target-sites.csv --label NAME
python3 docs/measurements/boa-speed/bench.py report results/NAME.tsv results/baseline.tsv
```

`--builds before=PATH,after=PATH` compares two builds of Boa instead: each site runs on both, one after the other, before the next site starts. That is how a step is measured, because the build machine is shared.

### Which figure to read

- **Processor time** (all threads of the process) is the figure for comparing. Other programs on the machine make the clock run on, and this much less.
- **Time on the clock** is what a user waits for. It is printed too; work on several cores will show there and not in the processor time.
- **Instructions executed** do not depend on the load at all. The machine is a virtual one without the processor's own counters, so Callgrind counts them, in the counted steps only. It is 50 to 60 times slower than a plain run. An instruction is not a fixed time: a change that waits less for memory shows in the time and not here.

### What the list leaves out, and what weighs double

- **Thirteen sites are not in it because Boa does not finish them** (positions 26, 40, 44, 50, 56, 84, 116, 145, 146, 163, 166, 177 and 190). SpiderMonkey finishes all thirteen. The benchmark therefore leaves out Boa's worst sites. Section 3 says where they stop.
- **Twelve entries of the list are one site**: Google's country domains (positions 1, 66 to 70, 73, 74 and 112 to 115) serve nearly the same scripts. They stay, because the list of sites was not made for this benchmark and is not changed for it; a gain on those scripts counts twelve times.
- The page is a stand-in, as in the older measurement: it calls fewer functions than a real page does.
- 18 steps end at a limit on all three engines (a loop that waits for a real page). They never count. They get a twentieth of the limit so that a run does not wait half a minute for each.
- Up to four timed processes run at once.

These rules were settled before the first baseline was taken.

### The allocator: a correction to the older figures

The browser allocates with jemalloc on Linux (`servo-allocator`). `preck-js-measure` did not: the figures of `boa-vs-spidermonkey.md` are with the C library's allocator, which is slower for Boa. The program now has the browser's allocator. On the ten heaviest sites that takes 1.35 times less processor time (115,346 ms before, 85,546 ms after, median of three runs), and on the hot loops 1.31 times *more* (8,163 ms and 10,693 ms). **This is not a step towards the goal.** The browser had that speed all along, so it went into the program before the baseline was taken. On Windows the browser uses the system's allocator; that is not measured here.

## 2. The baseline

Boa at the fork's commit `a15823b0`, the release profile that the browser is built with, the browser's allocator. 22 December 2026, five runs, all 108 sites. Milliseconds of processor time; in brackets the smallest and the largest run.

| Measure | Boa | SpiderMonkey, no compilers | SpiderMonkey | Boa is slower by | **100 times as fast is** |
| --- | ---: | ---: | ---: | ---: | ---: |
| First visit | **324,852** (315,008 to 338,465) | 46,886 (43,675 to 48,802) | 33,908 (32,827 to 36,056) | 6.9 and 9.6 | **3,249** |
| Later visit | **323,282** (315,681 to 344,066) | 46,847 (43,525 to 49,170) | 33,983 (33,027 to 36,280) | 6.9 and 9.5 | **3,233** |
| Hot loops | **10,341** (10,127 to 12,350) | 1,262 (1,255 to 1,268) | 186 (163 to 191) | 8.2 and 56 | **103** |

- The runs differ by up to 5% from the median, 19% for the hot loops. A step under 5% needs the instructions to be seen.
- 54% of Boa's time on a first visit is `Script::parse` (lexer, parser, early errors, scope analysis, optimiser).
- The middle site takes 2.3 s on Boa, the heaviest 11.6 s. Google's twelve entries are 6% of the sum.
- The older document has 442 s for its 8,161 steps on 188 sites, with the C library's allocator. The two are not comparable, and the goal is counted from this table.

Instructions executed, in millions, all 108 sites, one counted run:

| Measure | Boa | SpiderMonkey, no compilers | SpiderMonkey | Boa executes more by | 100 times fewer is |
| --- | ---: | ---: | ---: | ---: | ---: |
| First visit | **2,021,121** | 354,016 | 190,975 | 5.7 and 10.6 | 20,211 |
| Hot loops | **86,129** | 12,817 | 2,691 | 6.7 and 32 | 861 |

A later visit was not counted: Boa keeps nothing between two processes, so it executes what a first visit does. Callgrind collects only inside the function that runs a step, so what SpiderMonkey compiles on other threads is probably missing from its last column; that was not checked.

The hot loops one by one, milliseconds (median of five):

| Kernel | Boa | SpiderMonkey, no compilers | SpiderMonkey |
| --- | ---: | ---: | ---: |
| `fib(27)` | 120 | 69 | 3 |
| `sieve(2e6)` | 1,139 | 474 | 15 |
| `objects(3e5)` | 1,216 | 358 | 8 |
| `arrays(2e5)` | 558 | 147 | 14 |
| `strings(4e4)` | 5,063 | 71 | 16 |
| `json(2e4 x5)` | 2,118 | 143 | 126 |

Two of the six are 70% of the sum, and neither is slow because of the interpreter: section 6, step 3.

## 3. Where the time goes

Callgrind's profile of the ten heaviest sites (positions 53, 119, 129, 131, 135, 167, 171, 173, 175 and 184), first visit, 524,560 million instructions. It was made with the C library's allocator.

| Phase | Share |
| --- | ---: |
| Lexer, parser, early errors | 19.0% |
| Scope analysis | 21.1% |
| Optimiser (folding of constants) | 0.8% |
| Compile to bytecode | 34.9% |
| Everything else: running, start-up of built-ins, promise jobs | 24.2% |
| Garbage collection, in any phase | 5.0% |

| Kind of work | Share |
| --- | ---: |
| **Finding a name in a scope**: the search (22.8%), reading the strings that it compares (14.5%), comparing them (11.8%) | **about 49%** |
| Lexer | 8.0% |
| The parser's own code | 4.2% |
| Allocation: `malloc`, `free` and what they call | about 11% |
| Interpreter, built-ins, objects and properties | 13.4% |
| Garbage collection's own code | 4.2% |
| Interning | 1.0% |
| Walks over the tree for early errors | 1.0% |

"About": the C library on the machine has no names for its inner functions. The one that compares memory was told by its callers (the scope search calls it), and the ones that allocate by theirs.

**Half of the time is one linear search.** A scope kept its names in a list, and every use of a name compared strings through that list, then through the list of the scope outside it, and so on. The outer function of a bundle has thousands of names, and most uses of a name in the bundle pass through it. The scope analysis does this once for each use and the compiler once more. The older document put the cost at "scope analysis, 18.7%"; the compiler's half of it was hidden in "compile, 30.3%". It is not a cost that an interpreter has to have.

**The tree is copied.** `var_scoped_declarations` returned copies of the declarations, and a copy of `var a = function () { ... }` is a copy of the whole function. Each function was so copied once for every function around it, in the scope analysis and again in the compiler. An expression in parentheses was copied too, so `(function () { ... })()` copied the whole bundle once. On one site 12% of the instructions were copies of expressions, and freeing them comes on top.

### The same ten sites after step 1

22 December 2026, with the four topics of section 5 and the browser's allocator: 214,231 million instructions. The total is not to be held against the 524,560 above, because the allocator is another one; the comparison is in section 5.

| Phase | Before | After | Share after |
| --- | ---: | ---: | ---: |
| Lexer, parser, early errors | 99,597 | 61,990 | 28.9% |
| Scope analysis | 110,455 | 6,356 | 3.0% |
| Optimiser | 3,948 | 3,985 | 1.9% |
| Compile to bytecode | 182,989 | 23,753 | 11.1% |
| Everything else: running, start-up of built-ins, promise jobs | 127,571 | 118,147 | **55.1%** |
| Garbage collection, in any phase | 26,296 | 23,144 | 10.8% |

| Kind of work, after | Share |
| --- | ---: |
| Interpreter, built-ins, objects and properties | 32.9% |
| Lexer | 14.3% |
| Garbage collection's own code | 10.5% |
| Allocation | 8.3% |
| The parser's own code | 6.3% |
| Dropping values and strings | 5.2% |
| Compiler to bytecode | 3.8% |
| Scope analysis | 3.5% |
| Walks over the tree for early errors | 2.4% |
| Interning | 2.2% |

**More than half is now running, and it sits on a few sites.** Positions 135 and 175 are 44% of these instructions, and only 20% and 22% of theirs is parse and compile. On positions 53, 119 and 129 it is 89% to 96%. So there are two kinds of heavy site, and no single step helps both: functions that are not parsed help the second kind, and a cheaper call helps the first.

- **What the first kind spends:** position 175 makes five million function environments, each with a second object for its place in the chain, and collects garbage 170 times. Pushing the environment of a function, with the collections that it sets off, is 34% of that site and 16% of position 135.
- **The collector starts too often.** It runs when 1 MiB is in use, and sets the next limit at 1.4 times what was left. Each run looks at everything that is alive.

### The sites that Boa does not finish

| Positions | Where they stop |
| --- | --- |
| 84, 116, 145, 146 | over 7 GB of memory in the same 44 kB loader script. From reading it, it seems to loop on the stand-in page and allocate; that is not shown |
| 40, 44, 56, 190 | in one script that runs, over 100 s: interpreter, property lookup and garbage collection |
| 26, 50, 163, 177 | the script after the last one that ended runs in well under a second when it is alone. So what hangs depends on the scripts before it. Not explained yet |
| 166 | in the step after the scripts. Not profiled |

## 4. How far each way can go

A limit is what is left when a part costs nothing at all. The shares are those of section 13.3 of the older document (whole list: parse 52.6%, compile 30.3%, running 16.8%) and of the profile above (ten heaviest: 40.8%, 34.9%, 24.2%). They were taken before any step, and each step moves them.

| Way | Measure | Most it can bring alone | Why |
| --- | --- | ---: | --- |
| A parser and compiler that cost nothing | first visit | **4 to 6 times** | running is 17% to 24% and stays |
| Keeping compiled code between visits | later visit | **4 to 6 times** | the same: it saves parse and compile, and the code still runs |
| A compiler to machine code that makes running free | first visit | 1.2 to 1.3 times | it touches the 17% to 24% only |
| SpiderMonkey with all its compilers, as it is | first visit | 9.6 times | measured |
| The same | hot loops | 56 times | measured |
| Parse and compile on all cores | first visit, on the clock only | the 4 to 6 times above | and never more than the cores there are; the processor time grows a little |

**So, plainly: on a first visit none of the known ways reaches 100 times, and all of them together do not either.** 100 times is 3.2 s for 532 MB of script on 108 sites, 30 ms a site. SpiderMonkey, with thirty years of work and three compilers, takes 34 s. With parse and compile at zero, running would still have to be 17 to 24 times as fast as today, on code that mostly runs once and so gains little from a compiler.

- **Later visit:** kept code alone ends at 4 to 6 times. What goes further is not running the start-up at all (section 7, A).
- **Hot loops:** 100 times is 1.8 times faster than SpiderMonkey's compiled code. Two of the kernels are slow for reasons of their own and have more room than that; `fib`, `sieve` and `objects` need compiled code, and better code than SpiderMonkey's for the sum to get there.

A limit is not an end point (the owner, 22 December 2026). Section 7 is about ways round these.

## 5. Steps

The gain of each step is measured on its own, before and after in turns. The distance is measured on the whole list with everything merged so far; it is never the product of the gains.

### Step 1: the scope search and the parser, four topics of the fork

Ten heaviest sites, first visit, five runs in turns, 22 December 2026. Processor time in milliseconds, median (smallest to largest). Instructions in millions, on three of the ten (positions 53, 119 and 167).

| Boa | Processor time | Times less | Instructions | Times fewer |
| --- | ---: | ---: | ---: | ---: |
| Before (`a15823b0`) | 76,667 (74,152 to 77,695) | | 117,311 | |
| `scope-lookup` alone: a name is found by its hash | 45,494 (43,032 to 46,053) | 1.69 | 60,508 | 1.94 |
| `no-tree-copies` alone: functions are not copied | 77,283 (74,603 to 77,796) | 0.99 | 111,164 | 1.06 |
| `lexer-ascii` alone: cheaper steps in the lexer | 73,405 (72,304 to 74,745) | 1.04 | 111,862 | 1.05 |
| `binary-loop` alone: one loop for the operators from `\|` to `*` | 72,008 (70,698 to 74,353) | 1.06 | 114,625 | 1.02 |
| `object-literal-walk` alone (not merged, see below) | 73,905 (72,924 to 75,945) | 1.04 | 116,931 | 1.00 |
| **All five** | **35,170** (33,496 to 36,670) | **2.18** | **44,717** | **2.62** |

- **The gain is 2.18 times on these ten sites.** The distance is counted on all 108 when the browser has the new Boa. Sites with smaller bundles gain less, because their scopes are smaller.
- **Read the small ones by their instructions.** `object-literal-walk` executes the same number of instructions and still shows 4% less time, so 4% of time is not a gain by itself here.
- By site the five together bring 1.4 times (position 175) to 3.7 times (position 173).
- **Hot loops: no gain.** The sum went from 10,215 to 9,702 ms. Four of the single topics show about 7,800 ms, and that is not their work: the kernel `strings(4e4)` takes either 5.0 s or 2.65 s, always the same for one build, and nothing in these topics touches it. It does two things whose cost grows with the square of the length of the text (step 3). Why a build falls on one side or the other is not known. So a change of up to 2.4 s in the hot loops says nothing until both are gone.

### Tried and not merged

- **`object-literal-walk`: 0.3% fewer instructions.** The check for `({ a = 1 })` goes through every function once more for each function around it. Stopping it at function bodies is right and small, and does not show on the three sites that were counted. The branch `topic/object-literal-walk` of the fork keeps it, for a page with deeper nesting.
- **mimalloc in place of jemalloc: not a result.** The first table had it 2 times faster than the C library's allocator. That was wrong: four of the ten sites had stopped early (why is not known: the first three scripts of one of them run to their end under the benchmark's cap on address space), and a program that stops early looks fast. Over the six sites that finished, it takes about 1.2 times less than the C library's allocator, which is what jemalloc brings there too. `bench.py` now leaves a site that one build does not finish out of every row and says so.

## 6. The plan

In the order of expected gain for the work. An estimate is an estimate until its row is in section 5.

| | Step | Measure | Estimate | Reason |
| --- | --- | --- | --- | --- |
| 1 | The scope search, the copies of the tree, the lexer, one loop for operators: four topics in the fork | first, later | see section 5 | Half of the profile is the search. No new `unsafe`, no change of behaviour |
| 2 | Build settings: link-time optimisation, one codegen unit, profile-guided | all three | 1.2 times on pages, 1.4 on hot loops | Measured on the ten heaviest with the C library's allocator, three runs: link-time optimisation alone 1.10 and 1.13 times, with a profile 1.18 and 1.43. The profile came from 72 sites outside the benchmark. Measure again after step 1. The profile-guided part makes the release build a two-step one, which is a question for whoever owns the release workflow |
| 3 | `JSON.parse`, `split`, and the text that a regular expression runs on | hot loops; pages that load data as JSON | 2 to 3 times on hot loops | `JSON.parse` checks the text with one parser, then compiles it as a script and runs that. A regular expression copies the *whole* text to UTF-16 for each match, so `replace(/x/g, ...)` costs the length of the text times the number of matches. `split` looks for each separator from the front of the text again, because `index_of` steps through every position before the one it starts from. They are most of the two kernels that are 70% of the sum |
| 4 | Lazy compile: a function is compiled when it is first called | first, later | up to 1.2 times (section 13.3) | 90.6% of the functions are never called. The bookkeeping is known (section 13.5, A) |
| 5 | Pre-parse: a function that is not called gets no tree | first, later | with step 4, 1.3 to 1.9 times (section 13.3) | The largest known item for a first visit. Its early errors must stay, so it is a second, smaller parser and not a search for the closing brace |
| 6 | Parse and compile on other threads while the page downloads | first, on the clock | to be measured from the times per script | Boa's interner and strings belong to one thread; step 5 makes the unit of work small first |
| 7 | Compiled code kept between visits, per site, never from a private window | later | up to the 4 to 6 times of section 4 | Needs a form of the bytecode that is read in place, a design, and the Senior's review of the cache on disk |
| 8 | Interpreter: find names of the global object once, inline caches for more kinds of access, cheaper calls | hot loops, and the running part of pages | 2 to 4 times on `fib`, `sieve`, `objects` | SpiderMonkey's interpreter is 1.7 to 3.4 times faster on them without making machine code |
| 9 | A baseline compiler | hot loops | up to the 56 times of section 4 | **A design first.** Content processes may not make machine code |

After steps 1 and 2 the profile is taken again and the rest is put in order again.

**Where steps 6 and 7 attach.** Issue #614 (not merged when this was written) gives the browser one entry, `compile_script(cx, source, filename, first_line)` in `preck/js/src/boa/rust.rs`, and `execute_script` for its result. Both steps go behind `compile_script`:

- The key of kept code is `source` as it was passed, with the file name and the first line. `compile_script` itself puts `first_line - 1` line ends before the text, so the text that the parser sees is not the key.
- `compile_script` only parses. The bytecode is made at the first run and stays in the `Script`. So a cache cannot take it from what `compile_script` returns: it has to compile there, or be filled after the first run.
- Kept code is used only after the fetch has passed its checks (content security policy, integrity).

## 7. Inventions

These avoid work instead of doing it faster. For each: the most it can bring, what could break, and the smallest experiment that would prove or kill it.

What they are fed by, measured on the recording of 22 December (heavy sites, by bytes of script):

| | All 108 heavy sites | Google's domains counted once (97 sites) |
| --- | ---: | ---: |
| The same file, byte for byte, on two or more sites | 25.1% | 21.3% |
| The ten shared files with the most bytes | 11.6% | 10.2% |
| A whole file of a public npm package | 0.3% | not looked up apart |
| The same function text on two or more sites | 37.2% | 33.8% |
| The same, when names are numbered in order, so that a minifier's choice of names does not count | 42.1% | 39.0% |
| The same function text on ten or more sites | 15.8% | 11.7% |
| The same, names numbered, on ten or more sites | 20.0% | 16.1% |

The right column is the honest one: twelve domains of one company are not twelve sites.

The share that is the same a day later needs a second recording, on 23 December.

**A. A picture of the memory after start-up** (later visit). *Most:* the only way past the 4 to 6 times of kept code, because the scripts do not run; the cost becomes reading the picture, a few milliseconds for each 10 MB. *What could break:* the page would get another result if a script had read something that has changed: the time, a random number, a cookie, storage, the size of the window, the answer of a server. So each script is recorded with what it read, and its part of the picture is used only when every one of those reads gives the same again; from the first script that differs on, everything runs. It is kept per site and never made in a private window.

*The experiment was run, and the idea is dead in this form.* [`reads.py`](../measurements/boa-speed/reads.py) counts the reads on the 108 sites and weighs the scripts by their processor time on Boa:

| What is read | Time before the first script that reads it | Time in scripts that do not read it | Sites that never do |
| --- | ---: | ---: | ---: |
| The time | 5.5% | 34.3% | 2 |
| A random number | 5.0% | 37.5% | 2 |
| What the site stored (cookies, storage) | 10.9% | 54.9% | 5 |
| The size of the window | 58.5% | 94.9% | 31 |
| Any of them | **3.6%** | **30.9%** | 2 |

A picture of the beginning saves 3.6%. Even a picture for each script, if scripts did not depend on each other (they do), saves at most 31%: 1.4 times.

*What is left of it: a picture with holes.* A script mostly keeps the time that it read and does not decide by it. If a start-up takes the same path whatever the clock and the random numbers say, only those values differ in the picture, and they can be filled in again. *Smallest experiment:* run each site twice with another clock and other random numbers, and compare the order of the function calls. The share of the time in sites where it is the same is the most that this can bring.

**B. Run first, check beside it** (first visit, on the clock). A skimmer finds where function bodies end without a grammar, at about the speed of memory, and the script starts at once. The full syntax check of the skipped bodies runs on other threads, and nothing that the outside can see (a request, a paint, a message) leaves before it is done. *Most:* the parse of everything that is not called goes from the time that a user waits for: with step 4, up to the 4 to 6 times. *What could break:* a syntax error in a skipped body must stop the script before it did anything, so the engine must be able to go back to before the script; and a skimmer can take a division for a regular expression. *Smallest experiment:* the skimmer alone on the recorded scripts, its function ends against the parser's. One wrong end in 2.9 million functions decides whether it needs the check for that too.

**C. Functions of common libraries that ship with the browser, compiled** (first visit). Whole files are no use: 0.3% are files of a public package. By *function* it is up to 39%. The set is the same for everybody and nothing is looked up over the network, so it says nothing about a user. *Most:* that share of parse and compile, so well under 2 times. *What could break:* the size of the download; a function text that means something else inside another scope, so only the parsed form can be shared and not the scopes. *Smallest experiment:* how many functions make up half of the shared bytes. If it is over a hundred thousand, the idea is dead.

**D. The machine code of those functions in the signed program** (hot loops, first visit). It keeps the ban whole: a content process makes nothing. *Most:* bounded by C, times the 17% to 24% that is running. *Smallest experiment:* none of its own; it stands or falls with C.

**E. Compiled code kept in memory for the length of a visit.** The second page of a site loads mostly the scripts of the first. Nothing is written to disk, it is dropped with the site's last tab, and it works in a private window. *Most:* the 4 to 6 times, from the second page on. *What could break:* memory. *Smallest experiment:* record three pages of 20 sites and count the bytes of script that the second and third share with the first. The benchmark has no such measure, and it would get a line of its own and not change the three.

**F. The compiler in a process of its own** that hands finished machine code to the content process. *Most:* that of any compiler, section 4. *What could break:* the content process must be able to map code that it cannot write, which is what the ban is about. *Smallest experiment:* a design for the Senior, before any code.

Next come the experiments of A with holes and of B: they are the two that go past a limit of section 4, or change who waits for the work, and both need only the recording.
