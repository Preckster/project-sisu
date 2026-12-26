// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What compiling a module is likely to take, said before it is compiled
//! (`docs/design/boa-swap/milestone-8.md`, section 7).
//!
//! Cranelift cannot be stopped and does not say what it takes; an allocation that fails in it
//! ends the process. What makes it take much is values that differ where branches meet: each is
//! a parameter of that block, and each is alive beside all the others. So for each function
//! three things are counted: the branches (`br`, `br_if`, `if`, each target of a `br_table`),
//! the values (the locals that are written and the most that are on the stack) and the bytes.
//! The factors are fitted to figures measured with shapes that are slow to compile, and give
//! more than was measured. It is an estimate: a shape that nobody has found may pass it.

use wasmparser::{FuncValidatorAllocations, Operator, Parser, ValidPayload, Validator};

use super::{FEATURES_ON, Refusal};

/// The most that compiling one function may be estimated to take, in bytes.
const FUNCTION: u64 = 512 << 20;

/// The most that the estimates of a module's branches and values may come to, all functions
/// together. It bounds how long one compile runs: compiling does not hold what a function took
/// once the function is done.
const MODULE: u64 = 2 << 30;

/// A function whose branches and values come to less than this does not count for [`MODULE`]:
/// it compiles in a time that its bytes bound.
const SMALL: u64 = 1 << 20;

/// What one function has of what is counted.
#[derive(Clone, Copy, Default)]
struct Function {
    bytes: u64,
    /// Blocks, and places where control can go two ways.
    blocks: u64,
    branches: u64,
    values: u64,
}

impl Function {
    /// The estimate for the values that meet at branches.
    fn meeting(&self) -> u64 {
        let pairs = self.branches.saturating_mul(self.values);
        let alive = self.branches.min(self.values);
        pairs
            .saturating_mul(150)
            .saturating_add(alive.saturating_mul(alive).saturating_mul(680))
    }

    fn all(&self) -> u64 {
        self.meeting()
            .saturating_add(self.bytes.saturating_mul(25))
            .saturating_add((self.blocks + self.branches).saturating_mul(1_500))
    }
}

const TOO_COMPLEX: Refusal = Refusal::Limit("the module is too complex to be compiled");

/// Refuses a module that is estimated to take too much to compile.
///
/// The functions are validated here too: Wasmtime validates each as it comes to it, so a fault
/// in a later one must not leave an earlier one unlooked at.
pub(super) fn check(bytes: &[u8]) -> Result<(), Refusal> {
    let invalid = |error: wasmparser::BinaryReaderError| Refusal::Invalid(error.to_string());
    let mut validator = Validator::new_with_features(FEATURES_ON);
    let mut allocations = FuncValidatorAllocations::default();
    let mut module = 0_u64;
    for payload in Parser::new(0).parse_all(bytes) {
        let payload = payload.map_err(invalid)?;
        let ValidPayload::Func(function, body) = validator.payload(&payload).map_err(invalid)?
        else {
            continue;
        };
        let mut function = function.into_validator(allocations);
        let mut counted = Function {
            bytes: body.range().len() as u64,
            ..Function::default()
        };
        function
            .read_locals(&mut body.get_binary_reader())
            .map_err(invalid)?;
        let mut written = vec![false; function.len_locals() as usize];
        let mut highest = 0;
        let mut operators = body.get_operators_reader().map_err(invalid)?;
        while !operators.eof() {
            let (operator, offset) = operators.read_with_offset().map_err(invalid)?;
            function.op(offset, &operator).map_err(invalid)?;
            highest = highest.max(function.operand_stack_height());
            match operator {
                Operator::Block { .. } | Operator::Loop { .. } | Operator::Else => {
                    counted.blocks += 1;
                },
                Operator::CallIndirect { .. } | Operator::ReturnCallIndirect { .. } => {
                    counted.blocks += 1;
                },
                Operator::If { .. } => {
                    counted.blocks += 1;
                    counted.branches += 1;
                },
                Operator::Br { .. } | Operator::BrIf { .. } => counted.branches += 1,
                Operator::BrTable { targets } => {
                    counted.branches += u64::from(targets.len()) + 1;
                },
                Operator::LocalSet { local_index } | Operator::LocalTee { local_index } => {
                    written[local_index as usize] = true;
                },
                _ => {},
            }
        }
        allocations = function.into_allocations();
        counted.values =
            written.iter().filter(|written| **written).count() as u64 + u64::from(highest);
        if counted.all() > FUNCTION {
            return Err(TOO_COMPLEX);
        }
        if counted.meeting() > SMALL {
            module = module.saturating_add(counted.meeting());
            if module > MODULE {
                return Err(TOO_COMPLEX);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn function(bytes: u64, blocks: u64, branches: u64, values: u64) -> u64 {
        Function {
            bytes,
            blocks,
            branches,
            values,
        }
        .all()
    }

    /// The shapes that were measured, with what was counted in each.
    #[test]
    fn the_measured_shapes() {
        // A `br_table` of 50,000 targets with 100 locals: 29 s and 681 MiB.
        assert!(function(485_000, 50_000, 50_001, 102) > FUNCTION);
        // One across 10,000 live locals: 3.2 s and 907 MiB.
        assert!(function(130_000, 1_000, 1_001, 10_002) > FUNCTION);
        // 1,000 targets across 1,000 locals: 3.1 s and 821 MiB.
        assert!(function(22_000, 1_000, 1_001, 1_002) > FUNCTION);
        // 4,000 nested loops around 1,000 locals: 2.9 s and 427 MiB.
        assert!(function(40_000, 4_000, 4_000, 1_002) > FUNCTION);
        // Accepted: one long body, the locals of the largest number with no branch, and 100,000
        // nested blocks.
        assert!(function(7_654_300, 0, 0, 3) < FUNCTION);
        assert!(function(600_000, 0, 0, 50_000) < FUNCTION);
        assert!(function(700_000, 100_000, 100_000, 2) < FUNCTION);
    }
}
