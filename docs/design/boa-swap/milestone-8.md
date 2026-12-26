<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Milestone 8: WebAssembly on Wasmtime's interpreter

- **Status:** proposed; the code of its first part is not merged before this has had a second review
- **Date:** 26 December 2026
- **Issue:** [#1828](https://github.com/preck-dev/project-sisu/issues/1828)
- **Builds on:** [the plan](../boa-swap.md), 4.5 and 4.8; [decision record 0003](../../decisions/0003-boa-and-wasmtime.md) (Wasmtime 48, unchanged, from crates.io)

## In short

| Question | Answer |
| --- | --- |
| Where is it? | The engine half is `preck/js/src/boa/wasm/`: all of Wasmtime, and all `unsafe`. `script` has the WebIDL interfaces and calls it. Nothing outside `preck-js` names Wasmtime |
| Who allocates a memory? | Wasmtime. No `MemoryCreator`. A memory never moves |
| How does a growing memory detach its buffer? | Its buffer is host memory (6a-1); every change of the size is looked for at each crossing from Wasm to script |
| How does a call cross with `Send + Sync`? | A host function holds only a number and types. What it needs of script is in a thread-local stack of entered calls. There is no `unsafe impl Send` |
| What does a trap become? | `WebAssembly.RuntimeError`; a full stack, `RangeError` |
| What does an interrupt become? | The same end as a script's: Boa's interrupt error, which no `catch` sees |

## 1. What is built in which part

| Part | What |
| --- | --- |
| 8-2 | `validate`, `compile`, `instantiate`, `Module` (with `exports`, `imports`, `customSections`), `Instance`, functions in both directions, `CompileError`, `LinkError`, `RuntimeError` |
| 8-3 | `Memory`, `Table`, `Global` |
| 8-4, 8-5 | `externref`, `Tag`, `Exception`; the streaming forms, `Module` in a message |

Until 8-3, an import of a memory, table, global or tag is a `LinkError` that says it is not supported yet, and an instance's `exports` does not have the exports of those kinds. A page that reads them sees `undefined`.

## 2. The interfaces

They are written as WebIDL and go through the generator, in a file that begins `skip-unless ENGINE_BOA`. `run.py` sets `ENGINE_BOA` from its `--engine`, not from the Cargo features: with both features on, SpiderMonkey wins, and its build must not get a second `WebAssembly`. SpiderMonkey's generated code does not change.

The WebIDL parser does not know `[LegacyNamespace]`, and `Module` and `Instance` must not be names on the global (code that Emscripten writes reads a global `Module`). The Boa back end takes the namespace from `Bindings.conf` instead: the interface object is moved from the global to the namespace object when the realm is made, before any script runs, and its class string is `WebAssembly.Module`. The three error types are not WebIDL; `preck-js` defines them on the namespace at the same moment.

