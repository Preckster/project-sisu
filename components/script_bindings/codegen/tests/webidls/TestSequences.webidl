/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Sequences, records, `object` and `any`: https://webidl.spec.whatwg.org/#idl-sequence
[Exposed=Window]
interface TestSequences {
  [Cached, Pure] readonly attribute sequence<DOMString> names;
  sequence<long> sizes(sequence<DOMString> names);
  record<DOMString, long> counts(record<DOMString, DOMString> input);
  object? describe(any value);
  // A sequence of `any` and of `object`: the items are bare pointers, which the glue roots for the call
  // (`auto_root!`), and a result that the method fills in a rooted vector (`rooted_vec!`).
  sequence<any> echo(sequence<any> values);
  undefined keep(sequence<object> things);
  // An operation whose name is a keyword of Rust (as `IDBCursor.continue`), with an optional `any` argument and
  // an `any` result.
  any continue(optional any key);
  // A variadic argument and a sequence of an interface type: a rooted vector of handles to the DOM objects
  // (`rooted_vec!`) and a vector of roots, each given to the method as a row of references.
  unsigned long adopt(Node... nodes);
  unsigned long gather(sequence<Node> nodes);
};
