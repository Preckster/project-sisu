// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The same opcodes with the same checks as in [`crate::compile`], through Cranelift.

use cranelift_codegen::Context;
use cranelift_codegen::control::ControlPlane;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{
    AbiParam, Block, Function, InstBuilder, MemFlagsData, Signature, UserFuncName, Value, types,
};
use cranelift_codegen::isa::{CallConv, OwnedTargetIsa};
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};

use crate::{Op, TAG_INT, TAG_POINTER};

/// Cranelift for x86-64 with `opt_level` "none" or "speed".
#[must_use]
pub fn target(opt_level: &str) -> OwnedTargetIsa {
    let mut flags = settings::builder();
    flags.set("opt_level", opt_level).expect("a level");
    if opt_level == "none" {
        flags
            .set("regalloc_algorithm", "single_pass")
            .expect("an algorithm");
    }
    flags.set("enable_verifier", "false").expect("a switch");
    cranelift_codegen::isa::lookup(target_lexicon::triple!("x86_64-unknown-linux-gnu"))
        .expect("x86-64")
        .finish(settings::Flags::new(flags))
        .expect("the settings")
}

struct Lowering<'a> {
    b: FunctionBuilder<'a>,
    registers: Value,
    exit: Block,
}

impl Lowering<'_> {
    fn exit_if(&mut self, condition: Value, op: usize) {
        let next = self.b.create_block();
        let number = self.b.ins().iconst(types::I32, op as i64 + 1);
        self.b
            .ins()
            .brif(condition, self.exit, &[number.into()], next, &[]);
        self.b.switch_to_block(next);
    }

    fn load(&mut self, register: u32) -> Value {
        self.b.ins().load(
            types::I64,
            MemFlagsData::trusted(),
            self.registers,
            8 * register as i32,
        )
    }

    fn whole_number(&mut self, register: u32, op: usize) -> Value {
        let value = self.load(register);
        let tag = self.b.ins().ushr_imm_u(value, 48);
        let other = self
            .b
            .ins()
            .icmp_imm_u(IntCC::NotEqual, tag, TAG_INT as i64);
        self.exit_if(other, op);
        self.b.ins().ireduce(types::I32, value)
    }

    fn exit_if_pointer(&mut self, value: Value, op: usize) {
        let tag = self.b.ins().ushr_imm_u(value, 50);
        let pointer = self
            .b
            .ins()
            .icmp_imm_u(IntCC::Equal, tag, i64::from(TAG_POINTER));
        self.exit_if(pointer, op);
    }

    fn store(&mut self, register: u32, value: Value, op: usize) {
        let old = self.load(register);
        self.exit_if_pointer(old, op);
        self.b.ins().store(
            MemFlagsData::trusted(),
            value,
            self.registers,
            8 * register as i32,
        );
    }

    fn store_whole_number(&mut self, register: u32, value: Value, op: usize) {
        let wide = self.b.ins().uextend(types::I64, value);
        let tag = self.b.ins().iconst(types::I64, (TAG_INT << 48) as i64);
        let boxed = self.b.ins().bor(wide, tag);
        self.store(register, boxed, op);
    }
}

/// Machine code for a program that [`crate::decode`] has let through.
#[must_use]
pub fn compile(
    isa: &OwnedTargetIsa,
    context: &mut Context,
    frontend: &mut FunctionBuilderContext,
    ops: &[Op],
) -> Vec<u8> {
    let mut signature = Signature::new(CallConv::SystemV);
    signature
        .params
        .extend([AbiParam::new(types::I64), AbiParam::new(types::I64)]);
    signature.returns.push(AbiParam::new(types::I32));
    context.clear();
    context.func = Function::with_name_signature(UserFuncName::user(0, 0), signature);
    let mut b = FunctionBuilder::new(&mut context.func, frontend);
    let entry = b.create_block();
    b.append_block_params_for_function_params(entry);
    b.switch_to_block(entry);
    let (registers, state) = (b.block_params(entry)[0], b.block_params(entry)[1]);
    let exit = b.create_block();
    b.append_block_param(exit, types::I32);
    let blocks: Vec<Block> = ops.iter().map(|_| b.create_block()).collect();
    b.ins().jump(blocks[0], &[]);
    let mut l = Lowering { b, registers, exit };
    let trusted = MemFlagsData::trusted();
    for (at, op) in ops.iter().enumerate() {
        l.b.switch_to_block(blocks[at]);
        let mut falls_through = true;
        match *op {
            Op::Move { dst, src } => {
                let value = l.load(src);
                l.exit_if_pointer(value, at);
                l.store(dst, value, at);
            },
            Op::Constant { dst, index } => {
                let list = l.b.ins().load(types::I64, trusted, state, 24);
                let value = l.b.ins().load(types::I32, trusted, list, 4 * index as i32);
                l.store_whole_number(dst, value, at);
            },
            Op::Add { dst, a, b } => {
                let (a, b) = (l.whole_number(a, at), l.whole_number(b, at));
                let (sum, over) = l.b.ins().sadd_overflow(a, b);
                l.exit_if(over, at);
                l.store_whole_number(dst, sum, at);
            },
            Op::BitAnd { dst, a, b } => {
                let (a, b) = (l.whole_number(a, at), l.whole_number(b, at));
                let both = l.b.ins().band(a, b);
                l.store_whole_number(dst, both, at);
            },
            Op::Inc { dst, src } => {
                let value = l.whole_number(src, at);
                let one = l.b.ins().iconst(types::I32, 1);
                let (sum, over) = l.b.ins().sadd_overflow(value, one);
                l.exit_if(over, at);
                l.store_whole_number(dst, sum, at);
            },
            Op::JumpIfNotLess { to, a, b } => {
                let (a, b) = (l.whole_number(a, at), l.whole_number(b, at));
                let not_less = l.b.ins().icmp(IntCC::SignedGreaterThanOrEqual, a, b);
                l.b.ins()
                    .brif(not_less, blocks[to as usize], &[], blocks[at + 1], &[]);
                falls_through = false;
            },
            Op::Jump { to } => {
                l.b.ins().jump(blocks[to as usize], &[]);
                falls_through = false;
            },
            Op::CountRound => {
                let rounds = l.b.ins().load(types::I64, trusted, state, 0);
                let most = l.b.ins().load(types::I64, trusted, state, 8);
                let over = l.b.ins().icmp(IntCC::UnsignedGreaterThan, rounds, most);
                l.exit_if(over, at);
                let next = l.b.ins().iadd_imm_u(rounds, 1);
                l.b.ins().store(trusted, next, state, 0);
                let flag = l.b.ins().load(types::I64, trusted, state, 16);
                let set = l.b.ins().load(types::I8, trusted, flag, 0);
                l.exit_if(set, at);
            },
            Op::Return { src } => {
                let value = l.whole_number(src, at);
                l.store_whole_number(0, value, at);
                let zero = l.b.ins().iconst(types::I32, 0);
                l.b.ins().return_(&[zero]);
                falls_through = false;
            },
        }
        if falls_through {
            l.b.ins().jump(blocks[at + 1], &[]);
        }
    }
    l.b.switch_to_block(exit);
    let number = l.b.block_params(exit)[0];
    l.b.ins().return_(&[number]);
    l.b.seal_all_blocks();
    l.b.finalize(isa.frontend_config());
    context
        .compile(&**isa, &mut ControlPlane::default())
        .expect("Cranelift compiles it")
        .code_buffer()
        .to_vec()
}
