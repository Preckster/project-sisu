// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The way of machine code from a compiling process into a page's process that may not make any.
//!
//! Three processes, as the note proposes. The first one makes a piece of shared memory, the arena, and starts
//! the other two. The compiler has it mapped to write and not to execute. The page has it mapped to execute and
//! not to write, and is under the ban on new machine code. The page sends opcodes, the compiler writes code into
//! the arena and answers with its place, and Boa calls it.
//!
//! Prints `PASS`, `FAIL` or a measurement for each step; the exit code is 1 after any `FAIL`.

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod system;
#[cfg(windows)]
#[path = "windows.rs"]
mod system;

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use boa_engine::{Context, JsArgs, JsResult, JsValue, NativeFunction, Source, js_string};
use boa_machine_code_probe::{
    Code, HOT_LOOP, HOT_REGISTERS, HOT_ROUND, Op, call, compile, decode, encode, forbidden,
    hot_loop, microseconds,
};

/// 16 MiB of addresses; only what is written takes memory.
const ARENA: usize = 16 << 20;
/// What a request asks for: code in the arena, or nothing, to time the way alone.
const INTO_ARENA: u8 = 0;
const NOTHING: u8 = 1;
/// Code in shared memory of its own, whose descriptor is sent (Linux only).
#[cfg(target_os = "linux")]
const INTO_OWN_FILE: u8 = 2;

static FAILED: AtomicBool = AtomicBool::new(false);

fn check(what: &str, holds: bool) {
    if !holds {
        FAILED.store(true, Ordering::Relaxed);
    }
    println!("{} {what}", if holds { "PASS" } else { "FAIL" });
}

/// The answer to a request: whether there is code, its place and length, and how long the compiler worked.
struct Answer {
    done: bool,
    place: u32,
    length: u32,
    nanoseconds: u64,
}

impl Answer {
    const SIZE: usize = 20;

    fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut bytes = [0; Self::SIZE];
        bytes[0] = u8::from(self.done);
        bytes[4..8].copy_from_slice(&self.place.to_le_bytes());
        bytes[8..12].copy_from_slice(&self.length.to_le_bytes());
        bytes[12..].copy_from_slice(&self.nanoseconds.to_le_bytes());
        bytes
    }

    fn from_bytes(bytes: &[u8]) -> Self {
        let word =
            |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"));
        Self {
            done: bytes[0] == 1,
            place: word(4),
            length: word(8),
            nanoseconds: u64::from(word(12)) | u64::from(word(16)) << 32,
        }
    }
}

/// The compiler's side of the arena.
struct Arena {
    memory: *mut u8,
    next: usize,
}

impl Arena {
    /// Writes code and gives its place. When the arena is full it starts again: this probe never holds on to
    /// old code, and a real compiler has to know what is still in use.
    fn write(&mut self, code: &[u8]) -> usize {
        let room = code.len().next_multiple_of(64);
        if self.next + room > ARENA {
            self.next = 0;
        }
        let place = self.next;
        self.next += room;
        // SAFETY: `memory` is the arena, mapped to write, and `place + room` is inside it.
        unsafe {
            std::ptr::copy_nonoverlapping(code.as_ptr(), self.memory.add(place), code.len());
            std::ptr::write_bytes(self.memory.add(place + code.len()), 0xCC, room - code.len());
        }
        place
    }
}

/// Checks a request and compiles it; `None` when it is refused.
fn code_for(request: &[u8]) -> Option<Vec<u8>> {
    let code = compile(&decode(request).ok()?).code;
    (!forbidden(&code)).then_some(code)
}

/// One request of the compiler's loop that ends in the arena.
fn answer(kind: u8, request: &[u8], arena: &mut Arena) -> Answer {
    let start = Instant::now();
    let mut answer = Answer {
        done: true,
        place: 0,
        length: 0,
        nanoseconds: 0,
    };
    if kind != NOTHING {
        match code_for(request) {
            Some(code) => {
                answer.place = arena.write(&code) as u32;
                answer.length = code.len() as u32;
            },
            None => answer.done = false,
        }
    }
    answer.nanoseconds = start.elapsed().as_nanos() as u64;
    answer
}

thread_local! {
    static COMPILED: Cell<Option<Code>> = const { Cell::new(None) };
}

/// The function `compiled` of the script.
fn compiled(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let n = args.get_or_undefined(0).to_i32(context)?;
    let code = COMPILED.get().expect("code has been set");
    // SAFETY: `COMPILED` holds only what the compiler made of `hot_loop`.
    Ok(JsValue::new(
        unsafe { call(code, n) }.expect("only whole numbers"),
    ))
}

/// Code of `hot_loop` at a place that the compiler gave.
///
/// # Safety
/// The compiler's word is taken for what is there: the page's process can check no more than that the place is
/// in the arena, which is done here.
unsafe fn code_at(arena: *const u8, answer: &Answer) -> Code {
    assert!(answer.done && (answer.place as usize + answer.length as usize) <= ARENA);
    // SAFETY: Inside the arena, by the line above; what is there, by the caller.
    unsafe { std::mem::transmute::<*const u8, Code>(arena.add(answer.place as usize)) }
}

/// Everything that the page's process does once it is confined. `ask` sends a request and waits.
fn page(arena: *const u8, mut ask: impl FnMut(u8, &[u8]) -> Answer) {
    let request = |ops: &[Op]| encode(HOT_REGISTERS, 2, ops);
    let small = request(&hot_loop(1));

    let mut wrong = small.clone();
    wrong[12 + 4..12 + 8].copy_from_slice(&HOT_REGISTERS.to_le_bytes());
    check(
        "a program that names a register that is not there gets no code",
        !ask(INTO_ARENA, &wrong).done,
    );

    // Boa calls the code.
    let first = ask(INTO_ARENA, &small);
    // SAFETY: The compiler was asked for `hot_loop`.
    COMPILED.set(Some(unsafe { code_at(arena, &first) }));
    let mut context = Context::default();
    context
        .register_global_callable(
            js_string!("compiled"),
            1,
            NativeFunction::from_fn_ptr(compiled),
        )
        .expect("a new name");
    context
        .eval(Source::from_bytes(HOT_LOOP))
        .expect("the loop");
    let mut run = |script: &str| {
        let start = Instant::now();
        let value = context.eval(Source::from_bytes(script)).expect("no error");
        (value.as_number(), start.elapsed().as_secs_f64())
    };
    let same = [0, 1, 2, 1000, 65537]
        .iter()
        .all(|n| run(&format!("compiled({n})")).0 == run(&format!("interpreted({n})")).0);
    check(
        "Boa calls the code, and it gives what the interpreter gives",
        same,
    );
    const ROUNDS: f64 = 3e6;
    for _ in 0..3 {
        let (slow, fast) = (run("interpreted(3000000)"), run("compiled(3000000)"));
        assert_eq!(slow.0, fast.0);
        println!(
            "one round of the loop: interpreter {:.1} ns, code {:.2} ns, {:.0} times less",
            slow.1 / ROUNDS * 1e9,
            fast.1 / ROUNDS * 1e9,
            slow.1 / fast.1
        );
    }
    let instructions = compile(&hot_loop(2)).instructions - compile(&hot_loop(1)).instructions;
    let round = compile(&hot_loop(1)).instructions
        - compile(&[
            Op::Constant { dst: 0, index: 0 },
            Op::Constant { dst: 1, index: 0 },
            Op::Jump { to: 0 },
        ])
        .instructions
        - (compile(&[Op::Return { src: 0 }]).instructions - 1);
    println!(
        "machine instructions: {round} for the {HOT_ROUND} opcodes of a round, {instructions} for 5 more opcodes"
    );

    // The way there and back.
    let mut measure = |name: &str, kind: u8, ops: &[Op], called: bool| {
        let request = request(ops);
        let mut inside = Vec::new();
        let mut times: Vec<u64> = (0..5000)
            .map(|_| {
                let start = Instant::now();
                let answer = ask(kind, &request);
                if called {
                    // SAFETY: The compiler was asked for `hot_loop`.
                    let result = unsafe { call(code_at(arena, &answer), 2) };
                    assert_eq!(result, Ok(1));
                }
                inside.push(answer.nanoseconds);
                start.elapsed().as_nanos() as u64
            })
            .collect();
        println!(
            "{name}, {} opcodes: {}",
            ops.len(),
            microseconds(&mut times)
        );
        println!("    of it in the compiler: {}", microseconds(&mut inside));
    };
    for copies in [1, 30, 200] {
        let ops = hot_loop(copies);
        measure("there and back, nothing compiled", NOTHING, &ops, false);
        measure(
            "there and back, compiled into the arena",
            INTO_ARENA,
            &ops,
            false,
        );
        if copies == 1 {
            measure("the same, and the first call", INTO_ARENA, &ops, true);
        }
    }
}

fn main() {
    system::main();
    if FAILED.load(Ordering::Relaxed) {
        std::process::exit(1);
    }
}
