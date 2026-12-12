/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Buffer sources: https://webidl.spec.whatwg.org/#idl-buffer-source-types
[Exposed=Window]
interface TestBuffers {
  ArrayBuffer take(ArrayBuffer buffer);
  undefined fill(ArrayBufferView view);
  Uint8Array bytes(Uint8Array source);
  readonly attribute Float32Array samples;
};
