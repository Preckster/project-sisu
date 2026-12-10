// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Served with a long cache lifetime and an ETag by the smoke test's server. The isolation test
// counts how often it is asked for, and whether the asking is a revalidation.
window.preckCachedScript = "loaded";
