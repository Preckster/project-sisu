// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How long the script's thread compiles for, at the most: run by hand, in a release build
//! (`docs/design/boa-swap/milestone-8.md`, section 7):
//!
//! `cargo test --release -p preck-js --no-default-features --features boa --test
//! wasm_compile_time -- --ignored --nocapture`

#![cfg(all(
    feature = "boa",
    not(feature = "spidermonkey"),
    target_pointer_width = "64"
))]

mod wasm_common;

use std::time::{Duration, Instant};

use boa_engine::Context;
use js::context::in_native_function;
use js::wasm;
use wasm_common::*;

/// What the longest of these may take on the CI runner, in a release build.
const THRESHOLD: Duration = Duration::from_secs(1);

fn time(what: &str, module: &[u8]) -> Duration {
    assert!(module.len() <= wasm::MODULE_BYTES, "{what} is not accepted");
    let mut context = Context::default();
    let start = Instant::now();
    in_native_function(&mut context, |cx| wasm::compile(cx, module).map(|_| ()))
        .expect("no exception")
        .expect("compiled");
    let taken = start.elapsed();
    println!("{what}: {} bytes in {taken:?}", module.len());
    taken
}

/// `local.get 0, local.get 0, i32.add, local.set 0`, over and over.
fn sums(length: usize) -> Vec<u8> {
    [0x20, 0x00, 0x20, 0x00, 0x6a, 0x21, 0x00].repeat(length / 7)
}

/// `local.get index` or `local.set index`, for an index of any size.
fn local(opcode: u8, index: usize) -> Vec<u8> {
    let mut code = vec![opcode];
    code.extend(number(index));
    code
}

const GET: u8 = 0x20;
const SET: u8 = 0x21;
const ADD: u8 = 0x6a;
const DROP: u8 = 0x1a;
/// `block` with no result.
const BLOCK: [u8; 2] = [0x02, 0x40];
const END: u8 = 0x0b;

/// Every one of `count` locals is set from the parameter, and only then is each read: all of
/// them are live at once.
fn set_all(count: usize) -> Vec<u8> {
    (1..=count)
        .flat_map(|index| [local(GET, 0), local(GET, 0), vec![ADD], local(SET, index)].concat())
        .collect()
}

fn read_all(count: usize) -> Vec<u8> {
    let mut code = local(GET, 0);
    for index in 1..=count {
        code.extend(local(GET, index));
        code.push(ADD);
    }
    code.push(DROP);
    code
}

fn many_locals(count: usize) -> Vec<u8> {
    [set_all(count), read_all(count)].concat()
}

/// A `br_table` with one target for each of `depth` nested blocks, with `count` locals live
/// across it.
fn branch_table(depth: usize, count: usize) -> Vec<u8> {
    let mut code = set_all(count);
    code.extend(BLOCK.repeat(depth));
    code.extend(local(GET, 0));
    code.push(0x0e);
    code.extend(number(depth));
    for target in 0..depth {
        code.extend(number(target));
    }
    code.extend(number(0));
    for block in 0..depth {
        code.push(END);
        // Something happens at each place where the table lands.
        code.extend(local(GET, block % count + 1));
        code.extend(local(SET, (block + 7) % count + 1));
    }
    code.extend(read_all(count));
    code
}

fn nested_blocks(depth: usize) -> Vec<u8> {
    let mut code = Vec::new();
    for _ in 0..depth {
        code.extend(BLOCK);
        // `local.get 0, br_if 0`.
        code.extend([GET, 0x00, 0x0d, 0x00]);
    }
    code.extend(std::iter::repeat_n(END, depth));
    code
}

#[test]
#[ignore = "a measurement, not a check"]
fn compile_time_at_the_limits() {
    let mut times = Vec::new();
    let mut one = |what: &str, locals: usize, body: &[u8]| {
        let module = Builder::default().function_with_locals("f", &[I32], &[], locals as u32, body);
        times.push((what.to_owned(), time(what, &module.build())));
    };
    // The limit of the JavaScript interface on one body is 7,654,321 bytes, and on locals
    // 50,000 with the parameters.
    one("one long body", 0, &sums(7_654_300));
    one("49,999 locals live at once", 49_999, &many_locals(49_999));
    one(
        "a br_table of 50,000 targets",
        100,
        &branch_table(50_000, 100),
    );
    one(
        "a br_table across 10,000 live locals",
        10_000,
        &branch_table(1_000, 10_000),
    );
    one("100,000 nested blocks", 0, &nested_blocks(100_000));

    let body = sums(65_000);
    let mut many = Builder::default();
    for index in 0..250 {
        many = many.function(&format!("f{index}"), &[I32], &[], &body);
    }
    let many = many.build();
    assert!(many.len() <= wasm::MODULE_BYTES);
    times.push(("many functions".to_owned(), time("many functions", &many)));

    let slow: Vec<_> = times.iter().filter(|(_, time)| *time > THRESHOLD).collect();
    assert!(slow.is_empty(), "over {THRESHOLD:?}: {slow:?}");
}
