// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the engine is given for positions (issue #372, rules LO3 and LP1 to LP5 of
//! `docs/design/location.md`): the window answers for the location itself, for every page.
//!
//! [`LocationGate`] is the engine's `GeolocationDelegate` for each page, installed beside
//! `ClipboardGate`. With a place it answers with the place's point and how accurate it is; with
//! none it answers that no position is available. It asks nobody and sends nothing, and it
//! never hands a request on, so the engine's own source (`DefaultGeolocationDelegate`, which on
//! Linux asks GeoClue) is not reached from the window. What it answers is decided in
//! `permission/location.rs`, which does not know the engine.
//!
//! A page that watches is told when it is on screen (LP3). The engine does not hold a position
//! back from a page that is behind: the documents of its pages are always visible, and hiding a
//! page only takes it out of what is painted. So the window holds it back itself: nothing is
//! told to a page of a tab that is behind, or that shows Settings or another page of the window
//! in front of it ([`Engine::set_covered_of`]).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use servo::{
    GeolocationDelegate, GeolocationError, GeolocationPositionData, GeolocationWatchId,
    PositionRequest, PositionWatch, PrefValue, WebView,
};

use super::{Engine, Shared};
use crate::permission::location::{Place, Position, Told, Watches, Why, told};

/// The place that the person chose, one for every page and every tab (LP1, LP6), which every
/// page's delegate reads when it is asked.
pub(super) type SharedPlace = Rc<RefCell<Option<Place>>>;

/// What one page keeps for the location: the watches that its document started, and whether the
/// window shows something in front of it.
#[derive(Default)]
pub(super) struct Tab {
    watches: RefCell<Watches<GeolocationWatchId, PositionWatch>>,
    covered: Cell<bool>,
    /// The document was told that no position is available because no place was chosen (LP5), by
    /// a request or by a watch: the window says so beside the site button (rule LQ3).
    told_none: Cell<bool>,
}

impl Tab {
    /// A new document has been told nothing yet.
    pub(super) fn new_document(&self) {
        self.told_none.set(false);
    }
}

/// The delegate of one page: its own state and the place that is shared.
pub(super) struct LocationGate {
    shared: Rc<Shared>,
    place: SharedPlace,
}

impl LocationGate {
    pub(super) fn new(shared: Rc<Shared>, place: SharedPlace) -> Self {
        LocationGate { shared, place }
    }
}

/// A position as the engine's types have it: the point and its accuracy, no height, direction
/// or speed (LP3).
fn data(position: Position) -> GeolocationPositionData {
    GeolocationPositionData::new(position.latitude, position.longitude, position.accuracy)
}

/// "No position is available", which is what a page that is allowed is told without a place
/// (LP5).
fn unavailable(why: Why) -> GeolocationError {
    GeolocationError::position_unavailable(why.message())
}

impl GeolocationDelegate for LocationGate {
    /// A page asks once: it is told what the place gives, or that no position is available.
    fn request_position(&self, _webview: WebView, request: PositionRequest) {
        match told(self.place.borrow().as_ref()) {
            Told::Position(position) => request.success(data(position)),
            Told::Unavailable(why) => {
                self.shared.location.told_none.set(true);
                request.failure(unavailable(why));
            },
        }
    }

    /// A page asks to be told of every change. It is told when its tab is on screen, which is
    /// the end of the engine's turn at the latest ([`Engine::spin`]).
    fn start_watch(&self, _webview: WebView, watch: PositionWatch) {
        self.shared
            .location
            .watches
            .borrow_mut()
            .start(watch.id(), watch);
        self.shared.changed();
    }

    /// The page stops: nothing more is kept of the watch.
    fn stop_watch(&self, _webview: WebView, id: &GeolocationWatchId) {
        self.shared.location.watches.borrow_mut().stop(id);
    }
}

impl Engine {
    /// The place that every page that is allowed is told (LP1): none, or one. A page that
    /// watches is told of the change when it is on screen (LP3), at once if it is. A page that
    /// asked once is not told again by itself.
    pub fn set_place(&self, place: Option<Place>) {
        if *self.place.borrow() == place {
            return;
        }
        *self.place.borrow_mut() = place;
        self.follow_location();
    }

    /// The place that pages are told now.
    pub fn place(&self) -> Option<Place> {
        self.place.borrow().clone()
    }

    /// Says whether the window shows something in front of the page of the tab in this place
    /// (Settings, the downloads, the report: any page of the window's own), so that it is not
    /// "on screen" for a page that watches (LP3). The page is told what it missed when it is
    /// uncovered.
    pub fn set_covered_of(&self, index: usize, covered: bool) {
        let Some(view) = self.views.get(index) else {
            return;
        };
        if view.shared.location.covered.replace(covered) != covered && !covered {
            self.follow_location();
        }
    }

    /// Tells each page that watches what it has not been told yet, if its tab is the one that is
    /// shown and nothing is in front of it (LP3). Called when the place changes, when the tab
    /// that is shown changes, and at the end of every turn of the engine.
    pub(super) fn follow_location(&self) {
        let place = self.place.borrow();
        for (index, view) in self.views.iter().enumerate() {
            let on_screen = index == self.active && !view.shared.location.covered.get();
            view.shared.location.watches.borrow_mut().refresh(
                place.as_ref(),
                on_screen,
                |watch, told| match told {
                    Told::Position(position) => watch.update(data(*position)),
                    Told::Unavailable(why) => {
                        view.shared.location.told_none.set(true);
                        watch.error(unavailable(*why));
                    },
                },
            );
        }
    }

    /// Whether a page of the tab in front watches the position (`watchPosition`) and has not
    /// stopped: it counts as using the location on each day that it does while a place is chosen
    /// (rule PU3 of `docs/design/ux/permission-prompts.md`), since a place that does not change
    /// gives a watching page nothing new.
    pub fn is_watching(&self) -> bool {
        !self.view().shared.location.watches.borrow().is_empty()
    }

    /// Whether the page that is in front was told that no position is available because no
    /// place is chosen, and none is chosen still (rule LQ3): the window says so beside the site
    /// button, and the person can go to Settings. The label does not wait for a click, and it
    /// is gone when a place is chosen or when a new document is loaded.
    pub fn told_no_place(&self) -> bool {
        self.place.borrow().is_none() && self.view().shared.location.told_none.get()
    }

    /// For the self-check: makes the engine's own source answer, with the test position that its
    /// preferences name (latitude -37.0675, longitude -12.3111), and not by asking the system.
    /// A page that is told that position got its answer from the engine's own source, which the
    /// window must never reach (LT2): the check fails on it.
    pub fn arm_the_engines_own_source(&self) {
        self.servo.set_preference(
            "dom_geolocation_test_position_enabled",
            PrefValue::Bool(true),
        );
    }
}
