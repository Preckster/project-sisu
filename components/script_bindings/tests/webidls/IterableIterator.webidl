/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// The two results that `iterable.rs` names for the iterators of every `iterable`; internal to Servo. They are
// the objects that an iterator's `next` gives: https://webidl.spec.whatwg.org/#es-iterator
dictionary IterableKeyOrValueResult {
  any value;
  boolean done = false;
};

dictionary IterableKeyAndValueResult {
  sequence<any> value;
  boolean done = false;
};
