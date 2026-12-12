/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Inheritance, attributes (read-only, read-write, nullable, of an interface type) and constants:
// https://dom.spec.whatwg.org/#interface-node
[Exposed=Window]
interface Node : EventTarget {
  const unsigned short ELEMENT_NODE = 1;
  const unsigned short TEXT_NODE = 3;
  readonly attribute unsigned short nodeType;
  readonly attribute DOMString nodeName;
  attribute DOMString? nodeValue;
  readonly attribute Node? parentNode;
};
