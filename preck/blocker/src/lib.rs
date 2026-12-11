// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The content blocker (issue #248), as `docs/design/blocker-lists.md` (#222) specifies it.
//!
//! The crate does five things, each in a module of its own:
//!
//! - [`file`] reads the lists file and makes the checks of section 7 (BC1 to BC8). It is the
//!   only place that knows the form of the file (BF2), so the notices part that issue #252 adds
//!   before the lists is a change to one function.
//! - [`conditions`] works out which rules of a list are under a condition that holds for this
//!   browser (BK4), before the list is handed to the library.
//! - [`rules`] is the library's seat. It is the only module that names the matching library
//!   (`adblock`), so that the library can be swapped (`docs/decisions/0005-blocker-library.md`).
//! - [`start`] says which file a start reads (BC9) and whether a file named by the index is
//!   fetched at all (BC1, BC7, BC10).
//! - [`blocker`] holds the rules in use, builds new ones beside them (BC11), makes a request that
//!   comes in during a start wait (BQ1), and answers.
//!
//! [`policy`] says which stops are counted (BQ3, BQ6, BQ10). With the `engine` feature, `hook`
//! joins the blocker to the engine's request path.
//!
//! **Nothing here fetches anything.** There is no host yet, and no code of this crate opens a
//! connection (the test `no_network` reads the sources to keep it so). The lists file is read
//! from a path. It is a file of its own in the package: no list is built into the program, and
//! no compiled copy of the lists is kept in the package (a copy made on the person's computer
//! would be allowed, BF6; the first version makes none, because building takes a fraction of a
//! second, see the decision record).

pub mod blocker;
pub mod conditions;
pub mod file;
#[cfg(feature = "engine")]
pub mod hook;
pub mod policy;
pub mod request;
pub mod rules;
pub mod start;

pub use blocker::{Blocker, Offer, Source, State};
pub use file::{Example, Limits, ListEntry, ListsFile, Named, Refusal, Rule};
pub use request::{Answer, Question, RequestKind};
