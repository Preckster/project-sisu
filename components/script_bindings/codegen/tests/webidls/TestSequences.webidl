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
};
