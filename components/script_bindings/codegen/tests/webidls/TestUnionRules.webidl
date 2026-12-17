/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// One union for each rule by which the conversion of a union tells its members apart
// (https://webidl.spec.whatwg.org/#js-union), with no interface among the members, so that the types are not
// generic and a test can convert a value with them. `TestUnions.webidl` has the unions with an interface.

// A value that is an object and has `Symbol.iterator` is the sequence; any other value is the string.
typedef (sequence<long> or DOMString) TestSequenceOrString;
// An object is the sequence if it is iterable, and the record if it is not.
typedef (sequence<DOMString> or record<DOMString, DOMString>) TestSequenceOrRecord;
// An object, `null` and `undefined` are the dictionary; a number is the number. (The dictionary is in this file:
// the generator imports the dictionary of a union from the binding of the file that names it in the union.)
dictionary TestUnionOptions {
  long count = 0;
  DOMString name;
};
typedef (TestUnionOptions or long) TestDictionaryOrNumber;
// An object is the record.
typedef (record<DOMString, long> or DOMString) TestRecordOrString;
// An object is itself.
typedef (object or DOMString) TestObjectOrString;
// A boolean is the boolean, a number is the number, and every other value is the string.
typedef (boolean or DOMString or double) TestBooleanOrStringOrNumber;
// With no string among the members, a value that is neither a boolean nor a number converts to the number.
typedef (long or boolean) TestNumberOrBoolean;
// With no string and no number, every value converts to the boolean; an object is the sequence if it is iterable.
typedef (sequence<long> or boolean) TestSequenceOrBoolean;
// A sequence of unions, and a union in a record.
typedef sequence<(DOMString or long)> TestSequenceOfUnions;
typedef (record<DOMString, (DOMString or long)> or boolean) TestRecordOfUnionsOrBoolean;
// An object that is a view is the view and one that is an array buffer is the buffer; every other value, a
// `SharedArrayBuffer` and a plain object included, is the string.
typedef (ArrayBufferView or ArrayBuffer or DOMString) TestBufferOrString;
