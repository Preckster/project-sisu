# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Tests of the Boa back end of the binding generator (`boa.py`, issue 4 of docs/design/boa-swap/milestone-3.md).

The golden files of its output on the small set are checked by `test_generator.py`, like those of
SpiderMonkey's. These tests check what the goldens cannot say: that a stub replaces what it should and
nothing else, that the stubs and notes are what `stub_count.py` counts, and that all the files of the real set
generate, with the engine-independent half equal to SpiderMonkey's.
"""

import os
import subprocess
import sys
import tempfile
import unittest

from engine_independent import shared_half
from harness import CODEGEN, SCRIPT_BINDINGS, generate_real_set, generate_small_set

for path in (
    CODEGEN,
    os.path.join(SCRIPT_BINDINGS, "third_party", "WebIDL", "parser"),
    os.path.join(SCRIPT_BINDINGS, "third_party", "ply"),
):
    sys.path.insert(0, path)

from boa import load_missing_names, stub_conversions  # noqa: E402

STUB_COUNT = os.path.join(SCRIPT_BINDINGS, "..", "..", "docs", "design", "boa-swap", "measure", "stub_count.py")

TEXT = """
impl ToJSValConvertible for Colour {
    fn to_jsval(&self, cx: &mut JSContext, rval: MutableHandleValue) {
        pairs[*self as usize].0.to_jsval(cx, rval);
    }
}

impl FromJSValConvertible for Colour {
    type Config = ();

    fn from_jsval(cx: &mut JSContext, value: HandleValue, _option: ())
                         -> Result<ConversionResult<Colour>, ()> {
        let text = "} find_enum_value {";
        match find_enum_value(cx, value, pairs) {
            Err(_) => Err(()),
            Ok(_) => Ok(ConversionResult::Failure(c"'{}' is not a valid value".into())),
        }
    }
}
"""


def run_stub_count(files: dict[str, str]) -> str:
    with tempfile.TemporaryDirectory() as directory:
        for path, text in files.items():
            target = os.path.join(directory, *path.split("/"))
            os.makedirs(os.path.dirname(target), exist_ok=True)
            with open(target, "w", encoding="utf-8", newline="") as file:
                file.write(text)
        result = subprocess.run([sys.executable, STUB_COUNT, directory], capture_output=True, text=True, check=True)
        return result.stdout


class StubTests(unittest.TestCase):
    def test_a_conversion_that_names_what_is_not_on_boa_is_stubbed_and_the_rest_is_not(self) -> None:
        stubbed = stub_conversions(TEXT, "enum", "Colour", frozenset({"find_enum_value"}))
        self.assertIn('js::boa_stub!("enum Colour: from_jsval", "issue 12")', stubbed)
        # The signature stays, so does the other conversion, and nothing of the body remains.
        self.assertIn("-> Result<ConversionResult<Colour>, ()> {", stubbed)
        self.assertIn("pairs[*self as usize].0.to_jsval(cx, rval);", stubbed)
        self.assertEqual(1, stubbed.count("boa_stub"))
        self.assertNotIn("Failure", stubbed)
        # What follows the stubbed body is the end of the impl, not a piece of the body.
        self.assertTrue(stubbed.rstrip().endswith("}\n}"))

    def test_a_name_in_a_string_or_a_comment_is_not_a_use_of_it(self) -> None:
        text = 'fn to_jsval() { let name = "find_enum_value"; /* find_enum_value */ // find_enum_value\n }'
        self.assertEqual(text, stub_conversions(text, "enum", "Colour", frozenset({"find_enum_value"})))

    def test_nothing_is_stubbed_when_nothing_is_missing(self) -> None:
        self.assertEqual(TEXT, stub_conversions(TEXT, "enum", "Colour", frozenset()))

    def test_every_kind_has_the_issue_that_writes_its_conversions(self) -> None:
        for kind, issue in (
            ("enum", "issue 12"),
            ("dictionary", "issue 14"),
            ("union", "issue 15"),
            ("callback function", "issue 17"),
            ("callback interface", "issue 17"),
        ):
            text = "fn to_jsval(&self) { find_enum_value(); }"
            self.assertIn(f'"{issue}")', stub_conversions(text, kind, "X", frozenset({"find_enum_value"})))

    def test_a_function_with_generics_is_found(self) -> None:
        text = (
            "pub fn Call_<T: ThisReflector + OwnerWindow<D>>(&self, cx: &mut JSContext, thisObj: &T)"
            " -> Fallible<()> {\n        call_setup(cx, self, None, |cx| { Ok(()) })\n    }\n\n"
            "pub fn Call__<>(&self, cx: &mut JSContext) -> Fallible<()> {\n        call_setup(cx, self, None)\n    }\n"
            "pub fn Other(&self) {\n        nothing()\n    }\n"
        )
        stubbed = stub_conversions(text, "callback function", "Task", frozenset({"call_setup"}))
        self.assertEqual(2, stubbed.count("boa_stub"))
        self.assertIn('"callback function Task: Call_"', stubbed)
        self.assertIn('"callback function Task: Call__"', stubbed)
        self.assertIn("nothing()", stubbed)

    def test_the_list_of_missing_names_is_names(self) -> None:
        missing = load_missing_names()
        self.assertGreater(len(missing), 100)
        for name in ("find_enum_value", "get_dictionary_property", "RawHandleValue", "wrap_panic", "HeapUint8Array"):
            self.assertIn(name, missing)
        for name in ("JSContext", "HandleValue", "ToJSValConvertible", "DomRoot", "DOMString"):
            self.assertNotIn(name, missing, "a name that is on Boa")
        for name in missing:
            self.assertTrue(name.isidentifier(), name)


class SmallSetTests(unittest.TestCase):
    def test_boa_writes_the_files_that_spidermonkey_writes(self) -> None:
        self.assertEqual(sorted(generate_small_set("spidermonkey")), sorted(generate_small_set("boa")))

    def test_the_count_of_stubs_and_notes_is_what_the_files_hold(self) -> None:
        boa = generate_small_set("boa")
        stubs = sum(text.count("js::boa_stub!(") for text in boa.values())
        notes = sum(text.count("// boa: not yet written: ") for text in boa.values())
        self.assertGreater(stubs, 10)
        self.assertGreater(notes, 50)
        printed = run_stub_count(boa)
        self.assertIn(f"stubs (js::boa_stub!): {stubs}\n", printed)
        self.assertIn(f"glue not yet written (// boa: not yet written): {notes}\n", printed)
        self.assertIn(f"total: {stubs + notes}\n", printed)

    def test_spidermonkey_has_neither(self) -> None:
        printed = run_stub_count(generate_small_set("spidermonkey"))
        self.assertIn("stubs (js::boa_stub!): 0\n", printed)
        self.assertIn("glue not yet written (// boa: not yet written): 0\n", printed)

    def test_every_stub_names_an_issue_or_a_later_milestone(self) -> None:
        for path, text in generate_small_set("boa").items():
            for line in text.splitlines():
                if "js::boa_stub!(" in line:
                    with self.subTest(file=path, line=line.strip()):
                        self.assertRegex(line, r'"(issue \d+|6a|6e)"\)$')

    def test_a_file_that_needs_glue_says_which(self) -> None:
        event = generate_small_set("boa")["Bindings/EventBinding.rs"]
        for note in (
            "// boa: not yet written: entry points and member tables (issue 9)",
            "// boa: not yet written: Wrap (issue 9)",
            "// boa: not yet written: constructors (issue 11)",
            "// boa: not yet written: unforgeable members (issue 16)",
        ):
            self.assertIn(note, event)
        # What both engines write is there: the trait, and the dictionary of the constructor.
        self.assertIn("pub trait EventMethods<D: DomTypes> {", event)
        self.assertIn("pub struct EventInit {", event)
        self.assertNotIn("BindingTables", event)
        self.assertNotIn("JSClass", event)


class RealSetTests(unittest.TestCase):
    """All the files of `webidls/` generate with the Boa back end, and the half that does not depend on the
    engine is the same as SpiderMonkey's."""

    def test_all_the_files_generate_and_the_shared_halves_are_equal(self) -> None:
        spidermonkey = generate_real_set("spidermonkey")
        boa = generate_real_set("boa")
        self.assertEqual(sorted(spidermonkey), sorted(boa))
        bindings = [path for path in boa if path.startswith("Bindings/") and path.endswith("Binding.rs")]
        self.assertGreaterEqual(len(bindings), 570)
        for directory in ("ConcreteBindings/", "WebCryptoConcreteBindings/", "WebGPUConcreteBindings/"):
            self.assertTrue(any(path.startswith(directory) for path in boa), directory)
        for name in ("PrototypeList", "InheritTypes", "Globals", "DomTypes", "InterfaceTypes", "GenericUnionTypes"):
            self.assertIn(f"{name}.rs", boa)

        first, other = shared_half(spidermonkey), shared_half(boa)
        self.assertGreater(len(first), 1000)
        self.assertEqual(sorted(first), sorted(other), "the back ends do not write the same items")
        different = [key for key in first if first[key] != other[key]]
        self.assertEqual([], different[:10], f"{len(different)} items differ")

    def test_the_whole_crate_files_that_are_not_the_engines_are_the_same(self) -> None:
        spidermonkey = generate_real_set("spidermonkey")
        boa = generate_real_set("boa")
        for path in (
            "PrototypeList.rs",
            "InheritTypes.rs",
            "ConcreteInheritTypes.rs",
            "Globals.rs",
            "DomTypes.rs",
            "DomTypeHolder.rs",
            "InterfaceTypes.rs",
            "UnionTypes.rs",
            "ContentEventHandlerNames.rs",
            "doc/apis.html",
        ):
            with self.subTest(file=path):
                self.assertEqual(spidermonkey[path], boa[path])

    def test_the_count_of_stubs_falls_to_what_is_not_written(self) -> None:
        printed = run_stub_count(generate_real_set("boa"))
        self.assertRegex(printed, r"stubs \(js::boa_stub!\): [1-9]\d*\n")
        self.assertRegex(printed, r"glue not yet written \(// boa: not yet written\): [1-9]\d*\n")


if __name__ == "__main__":
    unittest.main()
