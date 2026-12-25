#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Puts the counter (`heat.rs`) into a checkout of Boa and into `preck/js-measure`. Not for a merge.

Usage: patch_heat.py BOA_CHECKOUT BROWSER_CHECKOUT

It stops at the first place that no longer looks as it did.
"""

import os
import shutil
import sys

boa, tree = sys.argv[1:]


def edit(path: str, pairs: list[tuple[str, str]]) -> None:
    with open(path) as file:
        text = file.read()
    for old, new in pairs:
        assert text.count(old) == 1, (path, old, text.count(old))
        text = text.replace(old, new)
    with open(path, "w") as file:
        file.write(text)


E = boa + "/core/engine/src/"
shutil.copy(os.path.join(os.path.dirname(os.path.abspath(__file__)), "heat.rs"), E + "vm/heat.rs")
edit(
    E + "vm/code_block.rs",
    [
        (
            "    pub(crate) debug_id: u64,\n",
            "    pub(crate) debug_id: u64,\n\n    #[unsafe_ignore_trace]\n    pub(crate) heat: Cell<u64>,\n",
        ),
        (
            "            debug_id: CodeBlock::get_next_codeblock_id(),\n",
            "            debug_id: CodeBlock::get_next_codeblock_id(),\n            heat: Cell::new(0),\n",
        ),
    ],
)
edit(
    E + "bytecompiler/mod.rs",
    [
        (
            "            debug_id: CodeBlock::get_next_codeblock_id(),\n",
            "            debug_id: CodeBlock::get_next_codeblock_id(),\n            heat: std::cell::Cell::new(0),\n",
        ),
    ],
)
edit(
    E + "vm/mod.rs",
    [
        ("mod call_frame;\n", "mod call_frame;\npub mod heat;\n"),
        (
            "        while let Some((opcode, pc)) = self.next_opcode() {\n"
            "            match self.execute_one(\n"
            "                |context, opcode| OPCODE_HANDLERS[opcode as usize](context, pc),\n"
            "                opcode,\n"
            "            ) {\n"
            "                ControlFlow::Continue(()) => {}\n"
            "                ControlFlow::Break(()) => return self.take_completion(),\n"
            "            }\n",
            "        loop {\n"
            "            let frame = self.vm.frame();\n"
            "            let pc = frame.pc as usize;\n"
            "            let code: *const CodeBlock = &raw const *frame.code_block;\n"
            "            let Some(byte) = frame.code_block.bytecode.bytes.get(pc) else {\n"
            "                break;\n"
            "            };\n"
            "            let opcode = Opcode::decode(*byte);\n"
            "            if pc == 0 {\n"
            "                heat::warm(&frame.code_block);\n"
            "            }\n"
            "            heat::ran(&frame.code_block, opcode);\n"
            "            let depth = self.vm.frames.len();\n"
            "            match self.execute_one(\n"
            "                |context, opcode| OPCODE_HANDLERS[opcode as usize](context, pc),\n"
            "                opcode,\n"
            "            ) {\n"
            "                ControlFlow::Continue(()) => {}\n"
            "                ControlFlow::Break(()) => return self.take_completion(),\n"
            "            }\n"
            "            let frame = self.vm.frame();\n"
            "            if self.vm.frames.len() == depth\n"
            "                && std::ptr::eq(code, &raw const *frame.code_block)\n"
            "                && (frame.pc as usize) <= pc\n"
            "            {\n"
            "                heat::warm(&frame.code_block);\n"
            "            }\n",
        ),
    ],
)
M = tree + "/preck/js-measure/src/main.rs"
edit(
    M,
    [
        (
            "                counted_step(|| engine.eval(name, text, want_value))\n",
            "                boa_engine::vm::heat::count(true);\n"
            "                let outcome = counted_step(|| engine.eval(name, text, want_value));\n"
            "                boa_engine::vm::heat::count(false);\n"
            "                outcome\n",
        ),
        (
            '            step("after", expression, true);\n        }\n    });\n',
            '            step("after", expression, true);\n        }\n        boa_engine::vm::heat::write();\n    });\n',
        ),
    ],
)
