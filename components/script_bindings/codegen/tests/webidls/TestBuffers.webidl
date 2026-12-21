/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Buffer sources: https://webidl.spec.whatwg.org/#idl-buffer-source-types

// Buffer sources as members of a dictionary (`EncapsulatedBits` of SubtleCrypto has two): the dictionary keeps them.
dictionary TestBufferOptions {
  ArrayBuffer buffer;
  ArrayBufferView view;
  Float32Array samples;
};

[Exposed=Window]
interface TestBuffers {
  // A copy of the bytes, in the reverse order, in a new buffer.
  ArrayBuffer take(ArrayBuffer buffer);
  // Writes to the bytes that the view looks at.
  undefined fill(ArrayBufferView view);
  // A copy of the bytes, each one more than it was, in a new array.
  Uint8Array bytes(Uint8Array source);
  // How many bytes the view looks at.
  unsigned long byteLength(ArrayBufferView view);
  // Detaches the buffer and gives its bytes to a new one.
  [Throws] ArrayBuffer transfer(ArrayBuffer buffer);
  // Keeps the view in a field of the object, and gives it back.
  undefined keep(ArrayBufferView view);
  (ArrayBufferView or ArrayBuffer) kept();
  // Gives back what it is given, as the member of the union that it was converted to.
  (ArrayBufferView or ArrayBuffer) describe((ArrayBufferView or ArrayBuffer) data);
  readonly attribute Float32Array samples;
};
