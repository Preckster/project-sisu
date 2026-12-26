# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Mutants of three topics of the Boa fork: further-prototypes, typed-elements, text-search (issue #561)."""

FEATURES = "boa_engine/annex-b,boa_engine/float16,boa_engine/intl_bundled,boa_engine/xsum"
TESTS = [
    ["-p", "boa_engine", "--features", FEATURES, "--lib", "--",
     "typed_array", "prototype_caches", "inline_cache", "conversions", "builtins::string"],
    ["-p", "boa_string", "--lib"],
]  # fmt: skip

ENGINE = "core/engine/src/"
CACHE = ENGINE + "vm/inline_cache/mod.rs"
OBJECT = ENGINE + "builtins/typed_array/object.rs"
KINDS = ENGINE + "builtins/typed_array/mod.rs"
SIMPLE = ENGINE + "vm/opcode/simple.rs"
TEXT = "core/string/src/str.rs"

MUTANTS = [
    ("further: no note on the object", CACHE, "        start.set_inherited_cached();\n", ""),
    ("further: no note on the way", CACHE, "        for shape in &shapes {\n            shape.set_inherited_cached();\n        }\n", ""),
    ("further: the shapes on the way are not looked at", CACHE,
     "            if object.shape().to_addr_usize() != expected.to_addr_usize() {\n",
     "            if expected.to_addr_usize() == usize::MAX {\n"),
    ("further: the shape of the holder is not looked at", CACHE,
     "    let same = object.borrow().shape().to_addr_usize() == last.to_addr_usize();\n",
     "    let same = last.to_addr_usize() != usize::MAX;\n"),
    ("further: a write takes data", CACHE, "(accessors_only && !slot", "(accessors_only && false && !slot"),
    ("further: a proxy on the way", CACHE, "!finds_names_by_shape(&prototype, &self.name)", "false"),
    ("further: the object itself is not looked at", CACHE,
     "        if start.lookup(&key).is_some() {\n            return;\n        }\n", ""),
    ("elements: a read without the bounds of the view", OBJECT,
     "    let Some(index) = array.validate_index_u64(index.into(), bytes.len()) else {\n        return Some(JsValue::undefined());\n    };\n",
     "    let index = u64::from(index);\n"),
    ("elements: a write without the bounds of the view", OBJECT,
     "    let place = array\n        .validate_index_u64(index.into(), bytes.len())\n", "    let place = Some(u64::from(index))\n"),
    ("elements: super[key] = value", SIMPLE, "let done = receiver == object\n", "let done = (receiver | 1) != 0\n"),
    ("elements: a detached buffer takes every value", OBJECT, "        return array.kind.write_number(value, None);\n", "        return true;\n"),
    ("elements: Int8 is read as Uint8", KINDS, "i8::from_ne_bytes(*bytes.first_chunk()?).into()", "(*bytes.first()?).into()"),
    ("elements: Uint16 is read as Int16", KINDS, "u16::from_ne_bytes(*bytes.first_chunk()?).into()", "i16::from_ne_bytes(*bytes.first_chunk()?).into()"),
    ("elements: a half always goes up", ENGINE + "builtins/number/conversions.rs", "Some(Ordering::Equal) => below % 2 == 1", "Some(Ordering::Equal) => true"),
    ("elements: any getter is taken for ours", OBJECT, "(ours == Some(true)).then(", "ours.is_some().then("),
    ("elements: Infinity and NaN are names", OBJECT, " | b'I' | b'N'", ""),
    ("elements: -0 and -1 are names", OBJECT, "b'0'..=b'9' | b'-' |", "b'0'..=b'9' |"),
    ("search: the last unit is not looked at (only slower, should survive)", TEXT, " & (end.into() == last)", " & (end.into() == last || true)"),
    ("search: no comparison of the whole", TEXT, ".all(|(&a, &b)| a.into() == b.into())", ".all(|_| true)"),
    ("search: the place in the block is lost", TEXT, "let place = block * BLOCK + i;", "let place = block * BLOCK + i / 2;"),
    ("search: from is not added", TEXT, "        found.map(|i| i + from_index)\n", "        found\n"),
]  # fmt: skip
