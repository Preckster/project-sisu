// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A very small baseline compiler for x86-64: one fixed piece of machine code for each opcode.
//!
//! The opcodes are the ones that Boa runs for the loop of [`hot_loop`], and the registers hold values in
//! Boa's own form (`core/engine/src/value/inner/nan_boxed.rs`). Whatever is not a whole number leaves the
//! code: a real compiler would go on in the interpreter from there. The programs come from a process that
//! is not trusted, so [`decode`] checks everything before [`compile`] writes a byte, and [`forbidden`]
//! looks through what was written.

#[cfg(feature = "cranelift")]
pub mod with_cranelift;

/// The first 16 bits of a whole number in Boa's form of a value.
pub const TAG_INT: u64 = 0x7FF9;
/// The first 14 bits of every value that is a pointer (object, string, symbol, big integer).
pub const TAG_POINTER: u32 = 0x1FFF;
pub const MOST_REGISTERS: u32 = 1024;
pub const MOST_CONSTANTS: u32 = 1024;
pub const MOST_OPS: usize = 4096;
/// No program of [`MOST_OPS`] needs more.
pub const MOST_CODE: usize = 1 << 20;

/// What the code needs besides the registers. It lives in the page's process, in memory that is not code.
#[repr(C)]
pub struct State {
    pub rounds: u64,
    pub most_rounds: u64,
    pub interrupt: *const u8,
    pub constants: *const i32,
}

/// Compiled code: registers and state in; 0 when it returned (the value is in register 0), or the number of
/// the opcode that it could not do, plus one. The same calling convention on every system.
pub type Code = unsafe extern "sysv64" fn(*mut u64, *mut State) -> u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Move {
        dst: u32,
        src: u32,
    },
    /// The number stays in the page's process: the code holds only its place in the list.
    Constant {
        dst: u32,
        index: u32,
    },
    Add {
        dst: u32,
        a: u32,
        b: u32,
    },
    BitAnd {
        dst: u32,
        a: u32,
        b: u32,
    },
    Inc {
        dst: u32,
        src: u32,
    },
    JumpIfNotLess {
        to: u32,
        a: u32,
        b: u32,
    },
    Jump {
        to: u32,
    },
    CountRound,
    Return {
        src: u32,
    },
}

#[must_use]
pub fn encode(registers: u32, constants: u32, ops: &[Op]) -> Vec<u8> {
    let mut words = vec![registers, constants, ops.len() as u32];
    for op in ops {
        words.extend(match *op {
            Op::Move { dst, src } => [0, dst, src, 0],
            Op::Constant { dst, index } => [1, dst, index, 0],
            Op::Add { dst, a, b } => [2, dst, a, b],
            Op::BitAnd { dst, a, b } => [3, dst, a, b],
            Op::Inc { dst, src } => [4, dst, src, 0],
            Op::JumpIfNotLess { to, a, b } => [5, to, a, b],
            Op::Jump { to } => [6, to, 0, 0],
            Op::CountRound => [7, 0, 0, 0],
            Op::Return { src } => [8, src, 0, 0],
        });
    }
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

/// Reads a program and refuses any that names a register, a constant or a place that is not there, or whose
/// last opcode can run on into whatever follows.
///
/// # Errors
/// What is wrong with it.
pub fn decode(bytes: &[u8]) -> Result<Vec<Op>, &'static str> {
    let mut words = bytes
        .chunks_exact(4)
        .map(|word| u32::from_le_bytes([word[0], word[1], word[2], word[3]]));
    let mut head = || words.next().ok_or("too short");
    let (registers, constants, count) = (head()?, head()?, head()? as usize);
    if registers == 0 || registers > MOST_REGISTERS || constants > MOST_CONSTANTS {
        return Err("too many registers or constants");
    }
    if count == 0 || count > MOST_OPS || bytes.len() != 12 + 16 * count {
        return Err("a wrong length");
    }
    let register = |r: u32| {
        if r < registers {
            Ok(r)
        } else {
            Err("no such register")
        }
    };
    let place = |to: u32| {
        if (to as usize) < count {
            Ok(to)
        } else {
            Err("a jump to nowhere")
        }
    };
    let constant = |i: u32| {
        if i < constants {
            Ok(i)
        } else {
            Err("no such constant")
        }
    };
    let mut ops = Vec::with_capacity(count);
    for word in bytes[12..].chunks_exact(16) {
        let part =
            |at: usize| u32::from_le_bytes([word[at], word[at + 1], word[at + 2], word[at + 3]]);
        let (kind, x, y, z) = (part(0), part(4), part(8), part(12));
        ops.push(match kind {
            0 => Op::Move {
                dst: register(x)?,
                src: register(y)?,
            },
            1 => Op::Constant {
                dst: register(x)?,
                index: constant(y)?,
            },
            2 => Op::Add {
                dst: register(x)?,
                a: register(y)?,
                b: register(z)?,
            },
            3 => Op::BitAnd {
                dst: register(x)?,
                a: register(y)?,
                b: register(z)?,
            },
            4 => Op::Inc {
                dst: register(x)?,
                src: register(y)?,
            },
            5 => Op::JumpIfNotLess {
                to: place(x)?,
                a: register(y)?,
                b: register(z)?,
            },
            6 => Op::Jump { to: place(x)? },
            7 => Op::CountRound,
            8 => Op::Return { src: register(x)? },
            _ => return Err("no such opcode"),
        });
    }
    if !matches!(ops.last(), Some(Op::Return { .. } | Op::Jump { .. })) {
        return Err("runs past its end");
    }
    Ok(ops)
}

/// Where a jump's distance has to be written, and to what.
enum Target {
    Op(u32),
    Exit(u32),
}

struct Writer {
    code: Vec<u8>,
    jumps: Vec<(usize, Target)>,
    /// Instructions written, without those of the exits.
    instructions: usize,
    op: u32,
}

impl Writer {
    fn put(&mut self, bytes: &[u8]) {
        self.code.extend_from_slice(bytes);
        self.instructions += 1;
    }

    fn with_place(&mut self, bytes: &[u8], place: u32) {
        self.put(bytes);
        self.code.extend_from_slice(&(8 * place).to_le_bytes());
    }

    fn jump(&mut self, bytes: &[u8], target: Target) {
        self.put(bytes);
        self.jumps.push((self.code.len(), target));
        self.code.extend_from_slice(&[0; 4]);
    }

    fn exit_if(&mut self, condition: u8) {
        let op = self.op;
        self.jump(&[0x0F, condition], Target::Exit(op));
    }

    /// `rax` or `rcx` = the register, which has to hold a whole number.
    fn whole_number(&mut self, second: bool, register: u32) {
        let (load, copy): (&[u8], &[u8]) = if second {
            (&[0x48, 0x8B, 0x8F], &[0x49, 0x89, 0xC9])
        } else {
            (&[0x48, 0x8B, 0x87], &[0x49, 0x89, 0xC1])
        };
        self.with_place(load, register); // mov rax|rcx, [rdi + 8 * register]
        self.put(copy); // mov r9, rax|rcx
        self.put(&[0x49, 0xC1, 0xE9, 0x30]); // shr r9, 48
        self.put(&[0x41, 0x81, 0xF9, 0xF9, 0x7F, 0, 0]); // cmp r9d, TAG_INT
        self.exit_if(0x85); // jne
    }

    fn exit_if_r9_is_a_pointer(&mut self) {
        self.put(&[0x49, 0xC1, 0xE9, 0x32]); // shr r9, 50
        self.put(&[0x41, 0x81, 0xF9, 0xFF, 0x1F, 0, 0]); // cmp r9d, TAG_POINTER
        self.exit_if(0x84); // je
    }

    /// The register = `rax`. What was in it must not be a pointer, which would have to be let go of.
    fn store(&mut self, register: u32) {
        self.with_place(&[0x4C, 0x8B, 0x8F], register); // mov r9, [rdi + 8 * register]
        self.exit_if_r9_is_a_pointer();
        self.with_place(&[0x48, 0x89, 0x87], register); // mov [rdi + 8 * register], rax
    }

    /// The register = the whole number in `eax`.
    fn store_whole_number(&mut self, register: u32) {
        self.put(&[0x4C, 0x09, 0xC0]); // or rax, r8
        self.store(register);
    }
}

pub struct Compiled {
    pub code: Vec<u8>,
    /// Machine instructions of all opcodes, without the exits.
    pub instructions: usize,
}

/// Machine code for a program that [`decode`] has let through.
#[must_use]
pub fn compile(ops: &[Op]) -> Compiled {
    let mut w = Writer {
        code: Vec::with_capacity(ops.len() * 64 + 64),
        jumps: Vec::new(),
        instructions: 0,
        op: 0,
    };
    w.put(&[0x49, 0xB8]); // mov r8, TAG_INT << 48
    w.code.extend_from_slice(&(TAG_INT << 48).to_le_bytes());
    let mut starts = Vec::with_capacity(ops.len());
    for (at, op) in ops.iter().enumerate() {
        w.op = at as u32;
        starts.push(w.code.len());
        match *op {
            Op::Move { dst, src } => {
                w.with_place(&[0x48, 0x8B, 0x87], src);
                w.put(&[0x49, 0x89, 0xC1]); // mov r9, rax
                w.exit_if_r9_is_a_pointer();
                w.store(dst);
            },
            Op::Constant { dst, index } => {
                w.put(&[0x4C, 0x8B, 0x56, 0x18]); // mov r10, [rsi + 24]
                w.put(&[0x41, 0x8B, 0x82]); // mov eax, [r10 + 4 * index]
                w.code.extend_from_slice(&(4 * index).to_le_bytes());
                w.store_whole_number(dst);
            },
            Op::Add { dst, a, b } => {
                w.whole_number(false, a);
                w.whole_number(true, b);
                w.put(&[0x01, 0xC8]); // add eax, ecx
                w.exit_if(0x80); // jo
                w.store_whole_number(dst);
            },
            Op::BitAnd { dst, a, b } => {
                w.whole_number(false, a);
                w.whole_number(true, b);
                w.put(&[0x21, 0xC8]); // and eax, ecx
                w.store_whole_number(dst);
            },
            Op::Inc { dst, src } => {
                w.whole_number(false, src);
                w.put(&[0x83, 0xC0, 0x01]); // add eax, 1
                w.exit_if(0x80);
                w.store_whole_number(dst);
            },
            Op::JumpIfNotLess { to, a, b } => {
                w.whole_number(false, a);
                w.whole_number(true, b);
                w.put(&[0x39, 0xC8]); // cmp eax, ecx
                w.jump(&[0x0F, 0x8D], Target::Op(to)); // jge
            },
            Op::Jump { to } => w.jump(&[0xE9], Target::Op(to)),
            Op::CountRound => {
                w.put(&[0x48, 0x8B, 0x06]); // mov rax, [rsi]
                w.put(&[0x48, 0x3B, 0x46, 0x08]); // cmp rax, [rsi + 8]
                w.exit_if(0x87); // ja
                w.put(&[0x48, 0x83, 0xC0, 0x01]); // add rax, 1
                w.put(&[0x48, 0x89, 0x06]); // mov [rsi], rax
                w.put(&[0x4C, 0x8B, 0x4E, 0x10]); // mov r9, [rsi + 16]
                w.put(&[0x41, 0x80, 0x39, 0x00]); // cmp byte [r9], 0
                w.exit_if(0x85);
            },
            Op::Return { src } => {
                w.whole_number(false, src);
                w.with_place(&[0x48, 0x89, 0x87], 0); // mov [rdi], rax
                w.put(&[0x31, 0xC0]); // xor eax, eax
                w.put(&[0xC3]); // ret
            },
        }
    }
    let instructions = w.instructions;
    let mut exits = vec![0; ops.len()];
    for (_, target) in &w.jumps {
        if let Target::Exit(op) = target
            && exits[*op as usize] == 0
        {
            exits[*op as usize] = w.code.len();
            w.code.push(0xB8); // mov eax, op + 1
            w.code.extend_from_slice(&(op + 1).to_le_bytes());
            w.code.push(0xC3); // ret
        }
    }
    for (at, target) in &w.jumps {
        let to = match target {
            Target::Op(op) => starts[*op as usize],
            Target::Exit(op) => exits[*op as usize],
        };
        let distance = (to as i64 - (*at as i64 + 4)) as i32;
        w.code[*at..*at + 4].copy_from_slice(&distance.to_le_bytes());
    }
    Compiled {
        code: w.code,
        instructions,
    }
}

/// Whether the bytes of a call of the system (`syscall`, `sysenter`, `int 0x80`, `int 0x2e`) or of a change of
/// the memory keys (`wrpkru`) are anywhere in the code, also across two instructions.
#[must_use]
pub fn forbidden(code: &[u8]) -> bool {
    code.windows(2)
        .any(|pair| matches!(pair, [0x0F, 0x05 | 0x34] | [0xCD, 0x80 | 0x2E]))
        || code.windows(3).any(|three| three == [0x0F, 0x01, 0xEF])
}

/// The source of the loop, for Boa.
pub const HOT_LOOP: &str = "function interpreted(n) { var s = 0; for (var i = 0; i < n; i++) { s = (s + i) & 65535; } return s; }";
/// Its constants.
pub const HOT_CONSTANTS: [i32; 2] = [0, 65535];
pub const HOT_REGISTERS: u32 = 7;
/// The register that holds `n` when the loop starts.
pub const HOT_ARGUMENT: usize = 2;
/// Opcodes of one round.
pub const HOT_ROUND: usize = 10;

/// `s = (s + i) & 65535` for `i` from 0 to `n`, with the ten opcodes that Boa runs for a round, `copies` times in
/// the round.
#[must_use]
pub fn hot_loop(copies: u32) -> Vec<Op> {
    let (s, i, n, old, sum, mask, before) = (0, 1, HOT_ARGUMENT as u32, 3, 4, 5, 6);
    let mut ops = vec![
        Op::Constant { dst: s, index: 0 },
        Op::Constant { dst: i, index: 0 },
        Op::Jump { to: 3 },
        Op::CountRound,
        Op::JumpIfNotLess { to: 0, a: i, b: n },
    ];
    for _ in 0..copies {
        ops.extend([
            Op::Move { dst: old, src: s },
            Op::Add {
                dst: sum,
                a: old,
                b: i,
            },
            Op::Constant {
                dst: mask,
                index: 1,
            },
            Op::BitAnd {
                dst: sum,
                a: sum,
                b: mask,
            },
            Op::Move { dst: s, src: sum },
        ]);
    }
    ops.extend([
        Op::Move {
            dst: before,
            src: i,
        },
        Op::Inc {
            dst: i,
            src: before,
        },
        Op::Jump { to: 3 },
    ]);
    let end = ops.len() as u32;
    ops[4] = Op::JumpIfNotLess {
        to: end,
        a: i,
        b: n,
    };
    ops.push(Op::Return { src: s });
    ops
}

/// The registers with which the loop starts.
#[must_use]
pub fn hot_registers(n: i32) -> [u64; HOT_REGISTERS as usize] {
    let mut registers = [TAG_INT << 48; HOT_REGISTERS as usize];
    registers[HOT_ARGUMENT] |= u64::from(n as u32);
    registers
}

/// Calls compiled code of [`hot_loop`] and gives the result, or the opcode at which it left.
///
/// # Safety
/// `code` is what [`compile`] made of [`hot_loop`].
pub unsafe fn call(code: Code, n: i32) -> Result<i32, u32> {
    let mut registers = hot_registers(n);
    let interrupt = 0_u8;
    let mut state = State {
        rounds: 0,
        most_rounds: u64::MAX - 1,
        interrupt: &raw const interrupt,
        constants: HOT_CONSTANTS.as_ptr(),
    };
    // SAFETY: By the caller; the registers and constants are as many as the program was checked with.
    match unsafe { code(registers.as_mut_ptr(), &raw mut state) } {
        0 => Ok(registers[0] as u32 as i32),
        at => Err(at - 1),
    }
}

/// Median, 95th in a hundred and least of some times in nanoseconds, as microseconds.
#[must_use]
pub fn microseconds(times: &mut [u64]) -> String {
    times.sort_unstable();
    let at = |share: usize| times[(times.len() - 1) * share / 100] as f64 / 1000.0;
    format!(
        "median {:.2} us, 95% within {:.2} us, least {:.2} us",
        at(50),
        at(95),
        at(0)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_names_what_is_not_there_is_refused() {
        let good = hot_loop(1);
        assert_eq!(decode(&encode(HOT_REGISTERS, 2, &good)).as_ref(), Ok(&good));
        let with = |op: Op| {
            let mut ops = good.clone();
            ops[5] = op;
            decode(&encode(HOT_REGISTERS, 2, &ops))
        };
        assert!(
            with(Op::Move {
                dst: HOT_REGISTERS,
                src: 0
            })
            .is_err()
        );
        assert!(
            with(Op::Move {
                dst: 0,
                src: HOT_REGISTERS
            })
            .is_err()
        );
        assert!(
            with(Op::Add {
                dst: 0,
                a: 0,
                b: u32::MAX
            })
            .is_err()
        );
        assert!(with(Op::Constant { dst: 0, index: 2 }).is_err());
        assert!(
            with(Op::Jump {
                to: good.len() as u32
            })
            .is_err()
        );
        assert!(
            decode(&encode(HOT_REGISTERS, 2, &good[..5])).is_err(),
            "runs past its end"
        );
        assert!(decode(&encode(MOST_REGISTERS + 1, 2, &good)).is_err());
        let mut bytes = encode(HOT_REGISTERS, 2, &good);
        bytes[12] = 9;
        assert!(decode(&bytes).is_err(), "no such opcode");
        bytes.pop();
        assert!(decode(&bytes).is_err(), "a wrong length");
    }

    #[test]
    fn a_call_of_the_system_is_found_at_any_place() {
        assert!(!forbidden(&compile(&hot_loop(30)).code));
        for bad in [
            &[0x0F, 0x05][..],
            &[0x0F, 0x34],
            &[0xCD, 0x80],
            &[0xCD, 0x2E],
            &[0x0F, 0x01, 0xEF],
        ] {
            let mut code = compile(&hot_loop(1)).code;
            code.splice(101..101, bad.iter().copied());
            assert!(forbidden(&code));
        }
    }
}
