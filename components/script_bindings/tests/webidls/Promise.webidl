/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// `D::Promise`: the generator writes no glue for it, and its configuration says that it is the engine's own.
// https://webidl.spec.whatwg.org/#idl-promise
[LegacyNoInterfaceObject, Exposed=Window]
// Need to escape "Promise" so it's treated as an identifier.
interface _Promise {};
