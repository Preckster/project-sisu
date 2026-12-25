// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How long the small compiler and, with the feature `cranelift`, Cranelift take for the same opcodes, and how
//! much code they write. Built with and without the feature, its size says what Cranelift adds to a program.

use std::hint::black_box;
use std::time::Instant;

use boa_machine_code_probe::{
    HOT_REGISTERS, compile, decode, encode, forbidden, hot_loop, microseconds,
};

fn time(name: &str, ops: usize, mut work: impl FnMut() -> usize) {
    let mut bytes = 0;
    let mut times: Vec<u64> = (0..2000)
        .map(|_| {
            let start = Instant::now();
            bytes = black_box(work());
            start.elapsed().as_nanos() as u64
        })
        .collect();
    println!(
        "{name:34} {ops:5} opcodes: {}, {bytes} bytes",
        microseconds(&mut times)
    );
}

fn main() {
    // One round of the loop, the mean of a block of code that is called over 100 times, and a large one.
    for copies in [1, 30, 200] {
        let ops = hot_loop(copies);
        let request = encode(HOT_REGISTERS, 2, &ops);
        time("small: check, compile, look through", ops.len(), || {
            let compiled = compile(&decode(&request).expect("a right program"));
            assert!(!forbidden(&compiled.code));
            compiled.code.len()
        });
        #[cfg(feature = "cranelift")]
        for level in ["none", "speed"] {
            use boa_machine_code_probe::with_cranelift;
            let isa = with_cranelift::target(level);
            let mut context = cranelift_codegen::Context::new();
            let mut frontend = cranelift_frontend::FunctionBuilderContext::new();
            time(&format!("Cranelift, {level}"), ops.len(), || {
                let ops = decode(&request).expect("a right program");
                with_cranelift::compile(&isa, &mut context, &mut frontend, &ops).len()
            });
        }
    }
}
