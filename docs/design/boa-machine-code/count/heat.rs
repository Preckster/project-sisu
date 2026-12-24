// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A counter for one measurement, not for a merge: which opcodes run in code that has run often.
//!
//! The heat of a code block is the number of its calls and of its jumps back so far. An opcode counts for the
//! limit N when the heat is above N at that moment: a compiler that starts after N calls or rounds would have
//! had this code ready.
#![allow(missing_docs, clippy::pedantic, clippy::print_stderr)]

use super::{CodeBlock, opcode::{InstructionIterator, Opcode}};
use std::cell::{Cell, RefCell};

pub(crate) const LIMITS: [u64; 10] = [0, 1, 10, 30, 100, 300, 1_000, 3_000, 10_000, 100_000];

struct Table {
    /// For each opcode, how often it ran while the heat was within each step of `LIMITS`.
    ran: [[u64; 10]; 256],
    /// For each limit: code blocks that went over it, their bytes and their opcodes.
    crossed: [[u64; 3]; 10],
}

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    static TABLE: RefCell<Table> = const { RefCell::new(Table { ran: [[0; 10]; 256], crossed: [[0; 3]; 10] }) };
}

/// Counts from now on, or not. The heat itself always grows.
pub fn count(on: bool) {
    ON.with(|o| o.set(on));
}

pub(crate) fn warm(code: &CodeBlock) {
    let heat = code.heat.get() + 1;
    code.heat.set(heat);
    // Over limit N when the heat is N + 1.
    if let Some(at) = LIMITS.iter().position(|limit| limit + 1 == heat) {
        let opcodes = InstructionIterator::new(&code.bytecode).count() as u64;
        TABLE.with(|t| {
            let row = &mut t.borrow_mut().crossed[at];
            row[0] += 1;
            row[1] += code.bytecode.bytes.len() as u64;
            row[2] += opcodes;
        });
    }
}

#[inline]
pub(crate) fn ran(code: &CodeBlock, opcode: Opcode) {
    if ON.with(Cell::get) {
        let heat = code.heat.get();
        let step = LIMITS.iter().rposition(|limit| heat > *limit).unwrap_or(0);
        TABLE.with(|t| t.borrow_mut().ran[opcode as usize][step] += 1);
    }
}

/// Writes the table to the file that `HEAT_OUT` names.
pub fn write() {
    use std::fmt::Write as _;
    let Ok(path) = std::env::var("HEAT_OUT") else {
        return;
    };
    TABLE.with(|t| {
        let t = t.borrow();
        let all: u64 = t.ran.iter().flatten().sum();
        // `bench.py` reads this line as the number of instructions.
        let mut text = format!("summary: {all}\n");
        for (at, limit) in LIMITS.iter().enumerate() {
            let [blocks, bytes, opcodes] = t.crossed[at];
            let _ = writeln!(text, "crossed\t{limit}\t{blocks}\t{bytes}\t{opcodes}");
        }
        for (number, row) in t.ran.iter().enumerate() {
            if row.iter().sum::<u64>() > 0 {
                let _ = write!(text, "ran\t{:?}", Opcode::decode(number as u8));
                for n in row {
                    let _ = write!(text, "\t{n}");
                }
                text.push('\n');
            }
        }
        if let Err(error) = std::fs::write(&path, text) {
            eprintln!("heat: {error}");
        }
    });
}
