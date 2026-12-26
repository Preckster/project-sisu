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
| How does a call cross with `Send + Sync`? | A host function holds only numbers. What it needs of script is in a thread-local stack of entered calls. There is no `unsafe impl Send` |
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

## 3. Store and engine

- **One `Engine` for the process,** with the target `pulley64` (`pulley32` where pointers are 32 bits). Cranelift runs, and writes bytecode only. `signals_based_traps` is off: Pulley checks its bounds itself, and Wasmtime then installs no signal handler in a process that has its own.
- **One `Store` for each realm,** made at the first use and kept in the realm's host data. So instances of one global can use each other's functions (and in 8-3 memories and tables), and all of it goes when the global goes. **A limit:** Wasmtime frees no instance before its store, so a page that instantiates again and again grows until it is left. Wasmtime's own limits (10,000 instances of a store) stay on.
- **The store holds no JavaScript value.** The functions that are imported, and the function objects of exports, are in the realm's host data, which Boa's collector traces; the store knows them by their index.
- A function of another realm that is imported is called as any JavaScript function. An exported function of the same store is linked directly, and a signature that differs is a `LinkError`.

## 4. A call, in both directions

A host function given to Wasmtime must be `Send + Sync`, and nothing of Boa's is. The host function captures one number, the index of its JavaScript function. Everything else is in one module, `wasm/bridge.rs`:

- **Script to Wasm.** The arguments are converted first (this runs script). Then an entry is pushed on a thread-local stack: the pointer to Boa's `Context` and the realm's state. The store is taken, the function is called, the entry is popped.
- **Wasm to script.** The host function reads the top entry. It keeps its `Caller` in the realm's state while script runs, so that a call from that script back into Wasm goes through the `Caller` and not through the store, which is borrowed. The pointer is there only as long as the host function runs, and is taken out while it is in use.
- **An exception** of the JavaScript function is kept in the state, Wasm is unwound with a marker error, and the same value is thrown again on the other side.
- **Depth.** At most 256 entries; then a `RangeError`. Boa's limit counts script frames, not the native stack that Wasmtime's entry uses.

The `unsafe` is two dereferences, of the `Context` and of the `Caller`, both in that module. Its rule: the reference that a pointer was made from is not used while the pointer is.

## 5. Traps and interrupts

| What | What script gets |
| --- | --- |
| A trap (`unreachable`, a bound, a division by zero, a call through a wrong type) | `WebAssembly.RuntimeError` with Wasmtime's description |
| The Wasm stack is full | `RangeError`, as for script |
| A `start` function traps | The same, from `instantiate` |
| The host interrupts | Boa's `RuntimeLimitError::Interrupted`: no `catch` or `finally` runs |

**Interrupting a loop.** Pulley does not read Boa's flag. The engine has epoch interruption: `request_interrupt_callback`, which sets the flag, then adds one to the engine's epoch. Every running store's callback looks at its own thread's flag: set, it ends with the interrupt; not set, it goes on. A call that begins while the flag is set ends at once. No timer thread runs.

## 6. Memory (for 8-3)

- **Wasmtime allocates.** A `MemoryCreator` would move the allocation to us and leave the hard part, a JavaScript buffer over bytes that Boa does not own, as it is; 6a-1 builds that.
- **A memory never moves:** `memory_may_move(false)`, with a reservation that holds the largest size a memory may reach. `memory.grow` beyond it gives -1. So a buffer that was not yet detached points at memory that is still there, and a mistake in detaching is a wrong value of `byteLength`, not a use after free. The reservation is address space only; on 32-bit targets the reservation is smaller and so is the largest memory.
- **Detaching.** `memory.grow` runs inside Wasm and tells nobody. The state lists the memories whose buffer script holds, with the size the buffer has. At each crossing from Wasm to script (a host function is entered; a call returns, by value or by trap) and in `Memory.prototype.grow`, a buffer whose memory has another size is detached, and the next read of `buffer` makes a new one. `grow(0)` detaches too, as the standard says.
- **A store that goes** takes its memories with it: the buffers are over memory of the host that "answers for its life" (6a-1), so each buffer keeps the state alive.

## 7. Compiling, and what a page may run

- `compile` and `instantiate` copy the bytes at the call. They compile on the script's thread; a large module stops the page's script meanwhile. `instantiate(bytes, …)` reads the imports in a job after the call, as the standard orders it. Compiling off the thread is left for when a real site needs it.
- `is_wasm_evaluation_allowed` of the content security policy is asked before compiling; refused is a `CompileError`.
- `v128`, `funcref` and `externref` cannot cross: a `TypeError` at the call. Threads and the garbage collection proposal are not built in, and a module that uses them does not compile.

## 8. Checks

- `preck-js`: tests of the bridge on a plain Boa context, and the check of the ban (`tests/no_new_machine_code.rs`) runs the same API under `PR_SET_MDWE`.
- `wasm/jsapi/` on both builds, with the Boa run under the ban; the figures are in the pull request. SpiderMonkey's run has its compilers ([`boa-swap.md`](../boa-swap.md), 4.5: without them it has no WebAssembly).

## 9. What can go wrong

| Risk | What would show it |
| --- | --- |
| A cycle through both collectors is never freed (R7): an imported function that holds the instance that imports it. Both are of one realm, so it goes with the global | Memory of a page that instantiates often |
| A page that instantiates in a loop (section 3) | The same |
| Pulley is too slow for a site | The runs of the target sites |
