# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Tests of the binding generator, at the level of text.

Run from the root of a checkout:

    python3 -m unittest discover -s components/script_bindings/codegen/tests

`webidls/` holds one small WebIDL file for each construct that the generator writes (`Bindings.conf` is its
configuration). The tests run `run.py` on that set with each back end, and:

* compare every file that it writes with the golden file under `golden/<engine>/`;
* compare the engine-independent half of the output of the back ends (`engine_independent.py`).

A golden file changes when the generator's output changes. After a change that is meant to change it, rewrite the
golden files of the back ends with

    UPDATE_GOLDENS=1 python3 -m unittest discover -s components/script_bindings/codegen/tests

and say in the pull request which golden files changed and why. The output depends on the order of the WebIDL
files and on Python's hash seed, so the tests pass `--sort-webidls` and `PYTHONHASHSEED=0` to the generator
(`harness.py`).

The design is in docs/design/boa-swap/milestone-3.md (decision D8, issue 2).
"""

import os
import unittest

from engine_independent import shared_half
from harness import generate_small_set, golden_files, short_diff, write_golden_files

# The back ends that `run.py --engine` has, in the order they were written. The first is the one that the
# others are compared with. Each later issue of the milestone that adds a back end adds its name here.
ENGINES = ("spidermonkey", "boa")


class GoldenTests(unittest.TestCase):
    """The output of each back end on the small set is what the golden files say."""

    def test_each_file_is_its_golden_file(self) -> None:
        for engine in ENGINES:
            with self.subTest(engine=engine):
                actual = generate_small_set(engine)
                if os.environ.get("UPDATE_GOLDENS"):
                    write_golden_files(engine, actual)
                expected = golden_files(engine)
                self.assertEqual(
                    sorted(expected),
                    sorted(actual),
                    f"the files that the {engine} back end writes are not the golden files",
                )
                for path in sorted(actual):
                    with self.subTest(engine=engine, file=path):
                        if expected[path] != actual[path]:
                            difference = short_diff(expected[path], actual[path], path)
                            self.fail(f"{path} is not its golden file:\n{difference}")

    def test_the_set_has_every_construct(self) -> None:
        """The output has something for each construct that the set is meant to hold, so a file that is
        dropped from the set does not make a golden file pass by being empty."""
        output = "\n".join(generate_small_set(ENGINES[0]).values())
        for name, needle in (
            ("a global", "Globals::WINDOW"),
            ("a namespace", "console"),
            ("a constructor", "fn Constructor("),
            ("a constant", "ELEMENT_NODE"),
            ("a static operation", "fn CanParse("),
            ("an enum", "pub enum TestDirection"),
            ("a dictionary", "pub struct TestOptions"),
            ("a dictionary with a buffer source", "pub struct TestBufferOptions"),
            ("an interface of a sub-crate", "impl<D: DomTypes> IDLInterface for TestJsonChild<D>"),
            ("a union", "pub enum NodeOrString"),
            ("a record", "Record<"),
            ("a callback function", "TestCallback"),
            ("a callback interface", "TestObserver"),
            ("a promise", "PromiseHelpers"),
            ("a borrowed string", "BorrowedDOMString::from_js_string("),
            ("a buffer source", "ArrayBufferView"),
            ("an indexed getter", "fn IndexedGetter("),
            ("a named getter", "fn NamedGetter("),
            ("an iterable", "get_iterable_length"),
            ("a pair iterable", "IterableIterator"),
            ("a maplike", "TestMaplike"),
            ("a setlike", "TestSetOfNames"),
            ("an unforgeable member", "isTrusted"),
            ("a forwarding setter", "fn set_child<"),
            ("a replaceable attribute", "fn set_length<"),
            ("a lenient setter", "fn set_lenient<"),
            ("a stringifier", "__stringifier"),
            ("the default toJSON", "toJSON"),
            ("an unscopable name", "unscopable_names"),
            ("a window alias", "legacy_window_aliases"),
        ):
            with self.subTest(construct=name):
                self.assertTrue(needle in output, f"{needle!r} is nowhere in the output")


class EngineIndependentHalfTests(unittest.TestCase):
    """What the plan says comes out the same for both engines does."""

    def test_the_back_ends_agree(self) -> None:
        first = shared_half(generate_small_set(ENGINES[0]))
        # With one back end, it is compared with a second run of itself, which also shows that the output is
        # the same every time. With two or more, the last is compared with the first.
        last = ENGINES[-1]
        other = shared_half(generate_small_set(last, "again" if last == ENGINES[0] else None))
        self.assertGreater(len(first), 30)
        self.assertEqual(sorted(first), sorted(other), "the back ends do not write the same items")
        for key in sorted(first):
            with self.subTest(item=key):
                self.assertEqual(first[key], other[key])

    def test_it_finds_each_kind_of_item_by_name(self) -> None:
        half = shared_half(generate_small_set(ENGINES[0]))
        for key in (
            "trait EventMethods",
            "trait TestDictionariesMethods",
            "enum TestDirection",
            "dictionary TestOptions",
            "dictionary EventInit",
            "union NodeOrString",
            "union StringOrLong",
            "interfaces ID",
            "interfaces EventTargetTypeId",
        ):
            with self.subTest(item=key):
                self.assertTrue(key in half, f"{key!r} is not found")

    def test_only_the_form_of_a_buffer_member_may_differ_in_a_dictionary(self) -> None:
        """The Boa back end holds a buffer-source member as the `Heap...` form of its type (`boa.py`,
        `heap_buffer_members`); the comparison allows that and nothing else, and a different member is noticed."""
        files = dict(generate_small_set(ENGINES[0]))
        path = "Bindings/TestBuffersBinding.rs"
        key = "dictionary TestBufferOptions"
        original = shared_half(files)[key]
        self.assertIn("Option<typedarray::ArrayBuffer>", original)

        files[path] = files[path].replace("Option<typedarray::ArrayBuffer>", "Option<typedarray::HeapArrayBuffer>")
        self.assertEqual(original, shared_half(files)[key])

        files[path] = files[path].replace("pub buffer:", "pub other:")
        self.assertNotEqual(original, shared_half(files)[key])

    def test_a_change_to_a_trait_is_noticed(self) -> None:
        """A comparison that cannot fail proves nothing: change one argument of one trait and see that the
        halves are no longer equal, and change only the layout and see that they still are."""
        files = dict(generate_small_set(ENGINES[0]))
        path = "Bindings/EventBinding.rs"
        text = files[path]
        header = "pub trait EventMethods<D: DomTypes> {"
        self.assertTrue(header in text)
        original = shared_half(files)

        files[path] = text.replace(header, "pub trait EventMethods<D: DomTypes>   {\n\n")
        self.assertEqual(original, shared_half(files), "a change of layout is not a change of the item")

        files[path] = "// a comment above everything\n\n" + text
        self.assertEqual(original, shared_half(files), "an item is found by its name, not by its line")

        files[path] = text.replace("fn Constructor(", "fn Constructed(", 1)
        self.assertNotEqual(original["trait EventMethods"], shared_half(files)["trait EventMethods"])

        files[path] = text.replace(header, header + "\n    fn Added(&self);", 1)
        self.assertNotEqual(original["trait EventMethods"], shared_half(files)["trait EventMethods"])


if __name__ == "__main__":
    unittest.main()
