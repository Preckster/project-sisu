/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// `D::GlobalScope`, which the crate's own code names 39 times. The real file is entirely internal to Servo:
// https://html.spec.whatwg.org/multipage/#global-object
[Exposed=Window, Inline]
interface GlobalScope : EventTarget {};
