/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// A descendant of an interface that has an unforgeable member: the parser repeats `isTrusted` in it, so that the
// wrapper of a `UIEvent` has the property too: https://webidl.spec.whatwg.org/#LegacyUnforgeable
[Exposed=Window]
interface UIEvent : Event {
  readonly attribute long detail;
};
