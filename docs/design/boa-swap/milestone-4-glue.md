<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Milestone 4, issue 18: the generated glue of the real interfaces runs

- **Issue:** [#447](https://github.com/Preckster/project-sisu/issues/447), issue 18 of [milestone 4](milestone-4.md) (section 7); milestone 3's check, section 8, item 3 ([`milestone-3-check.md`](milestone-3-check.md))
- **Code:** [`components/script/boa/test_window.rs`](../../../components/script/boa/test_window.rs) (`script::test::real_window`), [`tests/unit/script/glue.rs`](../../../tests/unit/script/glue.rs), [`measure/define_interfaces_real.rs`](measure/define_interfaces_real.rs)
- **Builds on:** [`interface-objects.md`](interface-objects.md) (D7, the figures that this page sets beside), [`global-interfaces.md`](global-interfaces.md), [`unforgeable-members.md`](unforgeable-members.md), [`teardown.md`](teardown.md), [`gc-stress.md`](gc-stress.md)

Until now the glue that the generator writes for the real interfaces was only compiled. The generator tests of milestone 3 run glue for a small set of interfaces; the real `DomTypeHolder`'s glue (`Node`, `Element`, `Document`, 400 more) ran nowhere. This issue makes a real `Window` in a test, calls the glue from JavaScript in its realm, and ends each test with the orderly shutdown and a check that no DOM object is left. It also measures the one thing that milestone 3 could only estimate: the time and the bytes of defining every interface in the real `Window`'s realm.

## In brief

| Question | Answer |
| --- | --- |
| Does the real glue run? | **Yes.** 9 tests in `tests/unit/script/glue.rs` pass on Boa, with and without `gc-stress`. |
| What does the definition of the real realm cost? | **5.2 ms (4.9 to 5.8) and 3.1 MB of `malloc` (1.0 MB of it in the collector's 7,797 allocations)** for the 410 global functions that the real `Window` has (360 of them interface objects; the others are the engine's own). Release build, seven runs. Milestone 3's figure for the page's realm was 5.8 ms and 5.0 MB. **The threshold of 20 ms holds with a margin of 3.8.** |
| Is the figure comparable? | Only per interface. The real realm defines **360 interface objects, not 583**: with the default preferences and Cargo features 189 of the 193 interfaces that the shape table of milestone 3 counted and the realm does not have are behind a `Pref`, `Func` or `SecureContext` (WebGPU, WebXR, Bluetooth, IndexedDB, Gamepad, service workers, the test interfaces and the like). Per interface it is 14 µs and 8.7 KB against milestone 3's 10 µs and 8.6 KB; if all 583 were defined, the same rates give about 8.4 ms and 5.1 MB, still inside the threshold (an extrapolation, not a measurement). |
| What did it find? | One stub that blocked every window: `document` was not defined on a window's global (section 3). One bug of the shutdown with two pages in a thread, which was in the harness, not in the product. |
| What does the CI step add? | **260 to 401 s (about 4 to 7 minutes) on the GitHub runner**, the build and the tests together, in three runs of the pull request (401 s in the run with `sccache` off, as the step now is), nearly all of it compiling the test crate with `gc-stress`; the tests themselves take 3 to 6 s (section 4). The first run showed that the step's build leaves the Linux job without disk for the step after it, so the job now deletes more of the runner image first (section 4). |

## 1. What was written

**`script::test::real_window`** (`components/script/boa/test_window.rs`, a `pub(crate)` module of `script::boa`, re-exported from `script::test`, on Boa only):

- `with_a_script_thread` makes a real `ScriptThread` on the test's own thread with dummy channels to the constellation, the embedder and the others (`make_current`: what `ScriptThreadFactory::create` does for a thread it starts), and runs the test on it.
- `Thread::load_about_blank` asks for a page as the constellation does (`ScriptThread::spawn_pipeline` for `about:blank`, with the real layout and the real image cache that the caller passes), runs the load to its end, and gives back the page. `with_a_window` is the one-page form that most tests use.
- `RealWindow` evaluates JavaScript in the global of the real `Window` (`eval_number`, `eval_bool`, `check`, which wraps a function around the code so that two checks do not meet, and `throws`) and `fire_trusted_event`, which fires an event as the browser fires one of its own (the steps of `Event::fire`; its `isTrusted` is true).
- **The orderly shutdown** is what the constellation does: every pipeline is exited (`exit_for_a_test`: `handle_exit_pipeline_msg` for each, and then `handle_exit_script_thread_msg`), every handle is dropped, the thread's collector is emptied, and `on_a_thread_of_its_own` **fails the test if the count of live DOM objects is not zero**. A test that fails still ends its thread in order (`catch_unwind`, then the shutdown, then the panic is resumed): without that the thread dies with a `Window` in the heap, and the abort of a thread-local destructor hides the test's message.
- **`gc-stress`** (`script/gc-stress`, `preck-js/gc-stress`): the thread of a test collects at every allocation. The set-up, a script thread and a page load with hundreds of thousands of allocations, is **not** under it (it would take hours; `SCRIPT_TEST_STRESS_SETUP=1` leaves it on); what each test does is.

**The tests** (`tests/unit/script/glue.rs`, 9):

| Test | What it calls |
| --- | --- |
| `the_realm_of_a_window_has_the_interfaces` | the interface objects of `Node`, `Document`, `Element`, `HTMLElement`, `EventTarget`, `DOMTokenList`, `Event`, `Window`, their chain of prototypes, `constructor`, `name`; the window's `document` (the real parser's `about:blank`: `html`, `head`, `body`); `new Node()` and `Node()` throw `TypeError` |
| `node_append_child` | `Node.appendChild` (the returned node, `firstChild`, `lastChild`, `nextSibling`, `previousSibling`, `childNodes` by index, `isConnected`, `contains`, `compareDocumentPosition`, moving a node, text and comment nodes, `HierarchyRequestError` for a cycle, `TypeError` for a null, a non-node, no argument, and a `this` that is no node) |
| `element_set_attribute` | `Element.setAttribute` (the value, `getAttribute`, `hasAttribute`, `attributes` by index, `getAttributeNames`, `removeAttribute`, lowercasing of the name, a number as value, `id`/`className`/`title`/`hidden` reflection in both directions, `toggleAttribute`, `getElementById`; `InvalidCharacterError` for `'a b'`, `TypeError` for one argument and a `this` that is the document) |
| `document_create_element` | `Document.createElement` (`localName`, `tagName`, `namespaceURI`, `ownerDocument`, the interface of each tag including `HTMLUnknownElement` and a custom name, `createElementNS` for SVG, `createDocumentFragment`, `createTextNode`, `createComment`; `DOMException` for four bad names, `TypeError` for no argument and a `this` that is not a document) |
| `dom_token_list_read_by_index` | `Element.classList` as a `DOMTokenList`: read by index (`list[0]`, `list['1']`, `list[3]` and `list[-1]` give `undefined`, `in`, `Object.keys`, the property descriptor of an index), `item`, `length`, `value`, iteration and `forEach`, the list that follows the attribute, `add`, `remove`, `toggle`, `contains`, `replace`, a write to an index that is ignored, `InvalidCharacterError` and `SyntaxError` |
| `event_dispatched_and_is_trusted` | an event made and dispatched from script (`isTrusted` false in every listener, the path, the phases) and ones that the browser fires from Rust (`Event::fire` at an element, the document and the window: `isTrusted` true, with bubbling), `isTrusted` as the unforgeable own accessor of milestone 3 (not configurable, not on the prototype, not assignable, not redefinable), `stopImmediatePropagation`, `preventDefault`, `CustomEvent`'s `detail`, `removeEventListener`, `once` |
| `more_of_the_generated_surface` | a dictionary argument (`attachShadow({ mode })`), a variadic union (`append('text', node, 'more')`), `innerHTML` and the collections that follow (`querySelectorAll`, `children`, `getElementsByTagName`), `[SameObject]`, `cloneNode`, `adoptNode` |
| `a_page_that_holds_a_lot_ends_with_no_live_object` | a page with 20 elements that hold expandos, a listener and a shadow root each, a kept collection, ended in order |
| `two_pages_in_one_thread_end_with_no_live_object` | two windows in one script thread (two realms of one world, milestone 4, D6), each with a kept node and an expando, ended in order |

Each of them ends in the shutdown above and the live-count check, so "ends with no live DOM object" is part of every test and not one of its own.

## 2. How they were run

```sh
# in the build container, from the root of a checkout
cargo test --locked -p script_tests --no-default-features --features boa -- glue:: --test-threads=1
cargo test --locked -p script_tests --no-default-features --features boa,gc-stress -- glue::
```

Both: **9 passed, 0 failed** (the plain run takes 0.4 to 1.1 s of test time, 0.3 s each; the run under `gc-stress` 2 to 3 s, the first time it was run on a loaded container 6 s). The tests do not need `--test-threads=1`; each makes a thread of its own.

## 3. What was found and fixed

1. **`document` was not defined on a window's global (the generator, `unforgeable_issue` in `codegen/boa.py`).** `unforgeable_issue` made every `[LegacyUnforgeable]` member of an interface that has cross-origin members wait for milestone 6e. `Window` has them, so its `document` (`[LegacyUnforgeable] readonly attribute Document document`) was not written, **on the global itself**, whose own `Wrap` defines its members on it (`define_global_properties`) and copies nothing from a holder. Without `document` no script of a page can reach the DOM, so every test failed on its first line. The function no longer waits for 6e on a global; `window`, `self`, `location` and `top`, which are `[CrossOriginReadable]`, still wait through `attribute_issue`. `test_boa` (101 tests) and `test_generator` pass; [`unforgeable-members.md`](unforgeable-members.md) and [`global-interfaces.md`](global-interfaces.md) say so in a line each.
2. **A failing test aborted the process.** A test that threw left its `Window` in the heap, and the thread's own thread-local destructors then panicked while the thread went down: "fatal runtime error: thread local panicked on drop", with the test's message lost. The harness now ends its thread in order whatever the test does (section 1).
3. **Two windows in one thread panicked at shutdown (`RefCell already borrowed` in `boa_gc::force_collect`, while the collector's `dump` dropped the second window).** `handle_exit_script_thread_msg` exits only the first pipeline it finds; the constellation tells the thread to exit each pipeline before the thread. The harness does the same (`exit_for_a_test`). Nothing in the product changes: this is how the constellation drives it, and `two_pages_in_one_thread_end_with_no_live_object` keeps it.
4. **The real `CookieStore` needs a real `GlobalScope`.** The measurement of milestone 3 used a realm of the simple class; the glue's `ConstructorEnabled` of `CookieStore` asks the realm's global for its `GlobalScope` (`global_scope_from_global`) and panics for one that is not a `Window`'s. The measurement uses real windows (section 5) and has no worker row, because a worker needs a real worker thread.

No stub was reached by the nine tests other than the one of item 1, and no panic other than items 2 to 4 (which are in the harness's area).

## 4. The cost in the pull request

A step of `build-linux.yml` (after the page tests of `preck-shell` and before the tests of the generated glue of `servo-script-bindings`, where `etc/ci/check_checks_doc.py` wants it: the steps are in alphabetical order of the command; row of `docs/checks.md`) builds the tests and runs them with `gc-stress`: **in the build container the build of the test crate with `gc-stress` took 126 s and 139 s in the two runs that timed it, and the tests 3 s and 6 s**, about 2 minutes 20 seconds together there. **On the GitHub runner, which is what the job pays, the step adds 260 to 401 s (about 4 to 7 minutes)**: the step prints the build and the tests together, and three runs of the pull request gave 327 s and 260 s with `sccache` on (which could not hit, as no run had saved these builds) and 401 s with it off, as the step now is (peak memory of the job 8,079 MiB in that run). Nearly all of it is compiling `script`, `layout` and the image cache again with the test crate's features: `gc-stress` changes the features of `preck-js`, and the Boa fork's own crates, which are the long part of a Boa build, are shared with the steps before it only where their flags are the same (those steps set `RUSTFLAGS: -D warnings`, this one does not). The step comes before "Save the build cache", so it runs with `sccache` off (`RUSTC_WRAPPER: ""`): its compiles would otherwise go into the saved cache, which is at its size limit, and push SpiderMonkey's entries out. It prints `sccache`'s "Compile requests" before and after the tests and fails if they differ. **It also takes disk.** The runner has 2 GB free after the tests of the job (the Linux job's disk is documented in `docs/checks.md`, "Disk on Linux"), and the first run of this pull request ended "No space left on device" in the next step (the SpiderMonkey build of `servo-script-bindings`, which builds `mozjs_sys` from its sources). The job now deletes eight more programs of the runner image at the start (`/usr/local/.ghcup`, `/usr/share/swift`, `/usr/lib/jvm`, `/usr/local/share/powershell`, `/usr/local/share/chromium`, and the Go, Ruby and PyPy folders of `/opt/hostedtoolcache`); the step "Make room on the disk" prints what that frees. It prints the seconds and the peak memory of the job. It runs only the tests of `glue.rs`: the other tests of the crate are SpiderMonkey's and `./mach test-unit` runs them.

## 5. The definition of every interface, in the real realm

**What was measured.** `measure/define_interfaces_real.rs` (the example `define_interfaces_real` of `script_tests`) loads two windows into one script thread. `define_all_exposed_interfaces::<DomTypeHolder>`, which the generated `Wrap` of the `Window` calls when the realm is made, is observed at its start and end (`script_bindings::boa::interface::observe_definition_of_all_interfaces`: a thread-local function pointer, none unless a measurement sets it, a read of a thread-local per realm otherwise), and the time and the bytes between the two are the figure. Redefining on a realm that already has the objects was tried first and measured nothing: it is a lookup (0.06 ms, no bytes). The bytes are `mallinfo2`'s in-use bytes, the resident set of the process, and the collector's own count of bytes and allocations (`boa_gc`). Each run is a process of its own; the median of seven runs, with the least and the greatest in brackets. Release build, AMD Ryzen 7 5800X, the team's build container, shared with other jobs.

```sh
cargo run --release -p script_tests --no-default-features --features boa,dom-live-count --example define_interfaces_real -- --runs 7 --raw
```

| realm | global functions with an upper-case name | define, ms | collection after it (frees nothing), ms | bytes, resident | bytes, `malloc` | bytes, collector | allocations in the collector |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| the real `Window`: `about:blank` loaded (realm, document, layout, parser) | 410 | 8.2 (7.6 to 8.8) | 0.4 (0.4 to 0.5) | 21,655,552 | 4,212,592 | 1,143,776 | 9,024 |
| **every interface of that realm defined** (`define_all_exposed_interfaces`, inside the load) | 410 | **5.2 (4.9 to 5.8)** | 0.0 | 5,771,264 (5.6 to 5.9 MB) | **3,126,400** | 976,456 | 7,797 |
| a second `Window` loaded after the first | 410 | 5.5 (5.3 to 5.6) | 0.8 (0.8 to 1.0) | 2,883,584 | 3,589,328 | 1,155,584 | 9,147 |
| every interface of the second realm defined | 410 | 5.0 (4.8 to 5.1) | 0.0 | 2,719,744 | 3,093,824 | 988,264 | 7,920 |

The bytes of the three counters differ in what they count: `malloc` is every allocation that the definition left alive (the native functions' closures, the property maps and shapes, the strings), and the collector's is the part of it that is garbage-collected objects. The first row is the upper bound that a page load pays at the realm (the whole load, `about:blank` with layout and parser, 8.2 ms); a page of the browser does the second row's work inside it.

**Beside milestone 3.** [`interface-objects.md`](interface-objects.md), "Eager definition": the page's realm, 583 interfaces, 5.8 ms (5.6 to 6.0), 4,990,128 bytes of `malloc`, 1,450,792 in the collector, 11,515 allocations in it; a second `Window` realm 6.3 ms and 5.07 MB; threshold 20 ms.

| | milestone 3 (shapes of the files, simple-class realm) | here (the real glue, a real `Window`) |
| --- | ---: | ---: |
| objects defined | 583 | 360 interface objects (410 global functions with an engine's 50) |
| time | 5.8 ms | 5.2 ms (second window: 5.0 ms) |
| `malloc` bytes | 4.99 MB | 3.13 MB (second window: 3.09 MB) |
| collector bytes, allocations | 1.45 MB, 11,515 | 0.98 MB, 7,797 |
| per interface | 10 µs, 8.6 KB | 14 µs, 8.7 KB |
| the threshold of 20 ms | 29% of it | **26% of it, a margin of 3.8** |

**Why the real realm has fewer objects.** The shape table of milestone 3 (`measure/interface_shapes.tsv`) counts every interface that the files expose to a `Window`, with every optional Cargo feature on and every preference taken as set. The real realm defines what the real `ConstructorEnabled` lets through with the default preferences and the default features of the build. The names that the realm does not have (193 of the 553 interfaces of the table that have an interface object and are exposed to a `Window`) were compared by a grep of the WebIDL: **189 of them have `Pref=`, `Func=` or `SecureContext` on the interface** (`GPU*`, `XR*`, `Bluetooth*`, `IDB*`, `Gamepad*`, `ServiceWorker*`, `Geolocation*`, `RTC*`, `FileSystem*`, `Test*` and the like), three are not functions (`CSS` and `console`, namespaces, and `NodeFilter`, a callback interface: they are objects that the count by function leaves out) and one was not found by name. This is not a check of each one; the generator's own rule is what decides, and `the_realm_of_a_window_has_the_interfaces` keeps the interfaces that matter. A browser with every preference on would define more, and the extrapolation in the table of the first section is what it would cost: about 8.4 ms and 5.1 MB, with a margin of 2.4.

**What the figure still leaves out**, as milestone 3's did: the `Guard` of each conditional member is in this figure now (it is part of the real glue) and the cold code is too, which is why the time per interface is higher (14 µs against 10 µs) and the bytes per interface are not. Not measured: a dedicated worker's realm (needs a real worker thread; milestone 3 had 1.7 ms for it) and a same-origin iframe (a second `Window` in the page, the 5.0 ms of the last row is the number to add for each). Three iframes on a page would pass 20 ms in all, as milestone 3 said; the lazier ways it described are still not needed for one window.

## 6. Not done here, and proposed

- **`window`, `self`, `location` and `top`** of a window's global are still 6e (`attribute_issue`); the tests use `globalThis` and never name them.
- **A worker row** for the measurement needs a real worker thread: a follow-up if the 20 ms threshold is ever approached by pages with iframes.
- **The set-up is not under `gc-stress`.** A script thread and a page load are hundreds of thousands of allocations, each a full collection; the tests that exercise the glue are. If a bug is suspected in the load itself, `SCRIPT_TEST_STRESS_SETUP=1` runs it, and it is slow.
- **Windows.** The step is Linux only, like every Boa step of the job.
