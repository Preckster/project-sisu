// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Permission questions (issue #322, `docs/design/ux/permission-prompts.md`): what a site may
//! ask for, what the person can answer, and what each answer remembers.
//!
//! * [`kind`] is what can be asked for, and what the engine's own list of kinds comes to.
//! * [`date`] is a day, which is all the profile keeps of when an allowance was last used.
//! * [`world`] is the rules: the tabs, the answers and the clocks, and what happens to a
//!   request. The tables of the specification, which a throwaway model worked, are its tests.
//! * [`question`] is the question itself: its lines, and the half second that its answers wait.
//! * [`location`] is what a page that is allowed to know the location is told (issue #372): the
//!   place, the position it comes to, and a page that watches.
//!
//! Nothing here knows about Iced, the engine or a file, so the tables are checked by
//! `cargo test -p preck-shell --no-default-features`. What the window does with it is in
//! `app.rs`, `engine.rs`, `site_view.rs`, `panel.rs` and `access.rs`.

pub mod date;
pub mod kind;
pub mod location;
pub mod question;
pub mod window;
pub mod world;

#[cfg(test)]
mod tests;

pub use date::Date;
pub use kind::{Feature, Form, Kind, Route};
pub use question::{Open, Pressed, Question};
pub use window::Permissions;
pub use world::{
    Answer, Closed, Outcome, Page, Remembered, RowFacts, RowState, Saved, Stored, TabId, TakenBack,
    World,
};

/// The kinds that this build asks about (rule PQ3). The camera and the microphone wait for
/// capture, which the engine does not ask the window about. So notifications and the clipboard
/// have a question here (the clipboard since issue #334: the window decides when a page reads
/// it, `ClipboardGate` in `engine.rs`), and a request for the location is refused without one.
/// The rules of the others are in `world.rs` and tested there.
///
/// The location joins this list with its question, and not before (rule LQ4 of
/// `docs/design/location.md`, issue #375). Since issue #372 the window answers for positions
/// itself (`LocationGate` in `engine/location.rs`), so the engine's own source, which on Linux
/// may ask services on the internet, is never reached; but the question that says which place
/// the page will be told, the label for a place that is missing and the place in Settings are
/// still to be built. Turning the location on is therefore a change to this list and to the
/// question (`question.rs`), not to this list alone.
pub const OFFERED: [Kind; 2] = [Kind::Notifications, Kind::Clipboard];
