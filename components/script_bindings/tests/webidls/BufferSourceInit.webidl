/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// The union that `buffer_source.rs` names, `GenericUnionTypes::ArrayBufferViewOrArrayBuffer`: the generator writes
// a union when something uses it, so a dictionary with a member of that type is the smallest use.
// https://webidl.spec.whatwg.org/#BufferSource
dictionary BufferSourceInit {
  required (ArrayBufferView or ArrayBuffer) data;
};
