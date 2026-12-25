// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the engine is given for positions (issues #372 and #376, rules LO1, LO3, LO4, LP1 to LP5
//! and LS1 to LS4 of `docs/design/location.md`): the window answers for the location itself, for
//! every page.
//!
//! [`LocationGate`] is the engine's `GeolocationDelegate` for each page, installed beside
//! `ClipboardGate`. It never hands a request on to the engine's own source unless the person
//! chose the system's service (below), so the engine's own source (`DefaultGeolocationDelegate`,
//! which on Linux asks GeoClue) is not reached from the window with the usual value. What it
//! answers is decided in `permission/location.rs`, which does not know the engine.
//!
//! * **The place** (the usual value, rule LO2): with a place it answers with the place's point
//!   and how accurate it is; with none it answers that no position is available. It asks nobody
//!   and sends nothing.
//! * **The system's service** (rule LS1, issue #376), only when the person chose it: the window
//!   asks the system, and only when a page that is allowed under this source asks (rule LS3): a
//!   request, or a page that starts to watch. Never when the window starts, when the setting is
//!   changed, or to see whether it would work. On Windows that is `Windows.Devices.Geolocation`
//!   (`windows_location.rs`); on Linux it is GeoClue, through the engine's own delegate for it,
//!   with the window looking at the answer first. A refusal, or a service that finds nothing,
//!   tells the page that no position is available (rule LS4) and nothing stands in for it (rule
//!   LO4): the window says so beside the row of the site button's panel. What the system answers
//!   is told to the page as the point and its accuracy, and nothing else (rule LP3).
//!
//! A page that watches is told when it is on screen (LP3). The engine gives a page no position
//! while its tab is behind (the page is then hidden), but it does not know of Settings or another
//! page of the window in front of a page. So the window holds a position back itself: nothing is
//! told to a page of a tab that is behind, or that shows such a page of the window in front of it
//! ([`Engine::set_covered_of`]). That holds for both sources.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

#[cfg(target_os = "linux")]
use servo::DefaultGeolocationDelegate;
use servo::{
    GeolocationDelegate, GeolocationError, GeolocationErrorKind, GeolocationPositionData,
    GeolocationResult, GeolocationWatchId, PermissionFeature, PipelineId, PositionRequest,
    PositionWatch, PrefValue, WebView,
};

use super::{Engine, Shared};
use crate::permission::location::{
    Found, Place, Position, Source, SystemService, Told, Trouble, Watches, Why, told,
};
use crate::permission::waiting::take_of_others;

/// How often a page that watches is told what the system's service says now, in seconds: a
/// judgement. The service is asked again for each, so it is not asked often.
pub(crate) const WATCH_EVERY: Duration = Duration::from_secs(15);

/// The place that the person chose, one for every page and every tab (LP1, LP6), which every
/// page's delegate reads when it is asked.
pub(super) type SharedPlace = Rc<RefCell<Option<Place>>>;

/// Where the position comes from, for every page and every tab (rule LO1).
pub(super) type SharedSource = Rc<Cell<Source>>;

/// How the system's service is reached, for every page and every tab.
pub(super) type SharedBackend = Rc<RefCell<Backend>>;

/// What a thread calls when it has told the window's thread something, so that the window looks.
pub(super) type Wake = Arc<dyn Fn() + Send + Sync>;

/// How the window reaches the system's location service (rule LS3).
#[derive(Clone)]
pub(super) enum Backend {
    /// A service that a thread of the window's own asks: on Windows the system's, and in the tests
    /// of rule LT6 a stand-in ([`crate::permission::location::StandIn`]).
    Service(Arc<dyn SystemService>),
    /// The engine's own source for it, which on Linux is GeoClue. It is reached through the
    /// engine's default delegate, and only when the person chose the system's service.
    #[cfg(target_os = "linux")]
    Engines(Rc<DefaultGeolocationDelegate>),
    /// This system has no service to ask: the setting is not shown, and a profile that asks for
    /// it is read as the place (`settings::window::source`).
    #[cfg_attr(any(windows, target_os = "linux"), allow(dead_code))]
    Nothing,
}

impl Backend {
    /// The service of the system that this copy was built for.
    pub(super) fn of_this_system() -> Backend {
        #[cfg(windows)]
        {
            Backend::Service(Arc::new(super::windows_location::WindowsService))
        }
        #[cfg(target_os = "linux")]
        {
            Backend::Engines(Rc::new(DefaultGeolocationDelegate::default()))
        }
        #[cfg(not(any(windows, target_os = "linux")))]
        {
            Backend::Nothing
        }
    }
}

/// What a thread tells the window's thread about a page: what the system answered.
#[derive(Clone)]
enum Event {
    /// The answer to a request.
    Answer(Found),
    /// The answer to a page that watches.
    Watch(GeolocationWatchId, Found),
}

/// What threads have told the window's thread about one page and it has not taken yet.
type Inbox = Arc<Mutex<Vec<Event>>>;

/// A page that watches while the person has chosen the system's service: what the system said
/// last, what the page was told last, and the way to tell it.
struct SystemWatch {
    id: GeolocationWatchId,
    /// The page's end of the watch. The window tells it, when its tab is on screen (rule LP3).
    page: PositionWatch,
    latest: Option<Found>,
    told: Option<Told>,
    /// Dropping it ends the thread that asks the system for this watch.
    _stop: Option<mpsc::Sender<()>>,
    /// On Linux, the engine's own source that watches for it, which is told to stop when the
    /// watch ends.
    #[cfg(target_os = "linux")]
    engines: Option<Rc<DefaultGeolocationDelegate>>,
}

/// What one page keeps for the location: the watches that its document started, and whether the
/// window shows something in front of it.
#[derive(Default)]
pub(super) struct Tab {
    watches: RefCell<Watches<GeolocationWatchId, PositionWatch>>,
    covered: Cell<bool>,
    /// The document was told that no position is available because no place was chosen (LP5), by
    /// a request or by a watch: the window says so beside the site button (rule LQ3).
    told_none: Cell<bool>,
    /// What the system's service was asked for this document, and answered, since the person
    /// chose it (rule LS3).
    inbox: Inbox,
    /// What went wrong the last time the system was asked for this document: the person is told
    /// why in the site button's panel (rule LS4). None when it gave a position, or was not asked.
    trouble: Cell<Option<Trouble>>,
    system_watches: RefCell<Vec<SystemWatch>>,
}

impl Tab {
    /// A new document has been told nothing yet, and the system is asked nothing more for the
    /// page that was left: a page that watched under the system's service keeps no watch (rule
    /// LS3). Servo keeps the old document in the history of the tab and says that its page has
    /// gone only when it is dropped from there, so this cannot wait for that.
    pub(super) fn new_document(&self, webview: &WebView, document: PipelineId) {
        self.told_none.set(false);
        self.trouble.set(None);
        let ended = take_of_others(&mut self.system_watches.borrow_mut(), document, |watch| {
            watch.id.pipeline_id
        });
        self.stop_system_watches(webview, ended);
    }

    /// Ends every watch under the system's service: no thread asks Windows for it any more, and
    /// on Linux GeoClue is told to stop.
    fn end_system_watches(&self, webview: &WebView) {
        let ended = self.system_watches.take();
        self.stop_system_watches(webview, ended);
    }

    fn stop_system_watches(&self, _webview: &WebView, ended: Vec<SystemWatch>) {
        #[cfg(target_os = "linux")]
        for watch in &ended {
            if let Some(delegate) = &watch.engines {
                delegate.stop_watch(_webview.clone(), &watch.id);
            }
        }
        drop(ended);
    }
}

/// The delegate of one page: its own state, the place that is shared, and what the system's
/// service is reached with.
pub(super) struct LocationGate {
    shared: Rc<Shared>,
    place: SharedPlace,
    source: SharedSource,
    backend: SharedBackend,
    wake: Wake,
}

impl LocationGate {
    pub(super) fn new(
        shared: Rc<Shared>,
        place: SharedPlace,
        source: SharedSource,
        backend: SharedBackend,
        wake: Wake,
    ) -> Self {
        LocationGate {
            shared,
            place,
            source,
            backend,
            wake,
        }
    }
}

/// A position as the engine's types have it: the point and its accuracy, no height, direction
/// or speed (LP3).
fn data(position: Position) -> GeolocationPositionData {
    GeolocationPositionData::new(position.latitude, position.longitude, position.accuracy)
}

/// "No position is available", which is what a page that is allowed is told without a place
/// (LP5), and when the system refuses or finds nothing (LS4).
fn unavailable(why: Why) -> GeolocationError {
    GeolocationError::position_unavailable(why.message())
}

/// What the page is told of what the system answered (rules LO4 and LS4).
fn result_of(found: Found) -> GeolocationResult {
    match found.told() {
        Told::Position(position) => Ok(data(position)),
        Told::Unavailable(why) => Err(unavailable(why)),
    }
}

/// What the engine's own source answered, as the window's types have it: the point and its
/// accuracy; a refusal; or no position.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn found_of(result: &GeolocationResult) -> Found {
    match result {
        Ok(position) => Found::Position(Position {
            latitude: position.latitude,
            longitude: position.longitude,
            accuracy: position.accuracy,
        }),
        Err(error) if matches!(error.kind, GeolocationErrorKind::PermissionDenied) => {
            Found::Refused
        },
        Err(_) => Found::Nothing,
    }
}

/// A thread tells the window's thread something about a page, and wakes the window.
fn tell(inbox: &Inbox, wake: &Wake, event: Event) {
    if let Ok(mut events) = inbox.lock() {
        events.push(event);
    }
    (**wake)();
}

impl LocationGate {
    /// A page that is allowed under the system's service asks once (rule LS3): the system is
    /// asked now, from a thread of its own, and the page is told what it answers (rule LO4).
    fn ask_the_system(&self, _webview: WebView, request: PositionRequest) {
        let high_accuracy = request.options().high_accuracy;
        let inbox = self.shared.location.inbox.clone();
        let wake = self.wake.clone();
        match &*self.backend.borrow() {
            Backend::Service(service) => {
                let service = service.clone();
                thread::spawn(move || {
                    let found = service.find(high_accuracy);
                    match result_of(found) {
                        Ok(position) => request.success(position),
                        Err(error) => request.failure(error),
                    }
                    tell(&inbox, &wake, Event::Answer(found));
                });
            },
            #[cfg(target_os = "linux")]
            Backend::Engines(delegate) => {
                let request = request.map_result(move |result| {
                    let found = found_of(&result);
                    tell(&inbox, &wake, Event::Answer(found));
                    result_of(found)
                });
                delegate.request_position(_webview, request);
            },
            Backend::Nothing => {
                self.shared.location.trouble.set(Some(Trouble::Nothing));
                request.failure(unavailable(Why::SystemNothing));
            },
        }
    }

    /// A page that is allowed under the system's service starts to watch (rule LS3): the system
    /// is asked now and again every [`WATCH_EVERY`], and the page is told what it answers when
    /// its tab is on screen (rule LP3).
    fn watch_the_system(&self, _webview: WebView, watch: PositionWatch) {
        let id = watch.id();
        let high_accuracy = watch.options().high_accuracy;
        let page = watch.clone();
        let inbox = self.shared.location.inbox.clone();
        let wake = self.wake.clone();
        let mut stop = None;
        #[cfg(target_os = "linux")]
        let mut engines = None;
        match &*self.backend.borrow() {
            Backend::Service(service) => {
                let (sender, receiver) = mpsc::channel::<()>();
                let service = service.clone();
                let key = id.clone();
                thread::spawn(move || {
                    loop {
                        let found = service.find(high_accuracy);
                        tell(&inbox, &wake, Event::Watch(key.clone(), found));
                        if !matches!(
                            receiver.recv_timeout(WATCH_EVERY),
                            Err(RecvTimeoutError::Timeout)
                        ) {
                            break;
                        }
                    }
                });
                stop = Some(sender);
            },
            #[cfg(target_os = "linux")]
            Backend::Engines(delegate) => {
                let key = id.clone();
                // What the engine's source says is for the window to look at and to tell the page
                // when the tab is on screen: nothing is passed on from here.
                let watch = watch.map_results(move |result| {
                    tell(&inbox, &wake, Event::Watch(key.clone(), found_of(&result)));
                    None
                });
                delegate.start_watch(_webview, watch);
                engines = Some(delegate.clone());
            },
            Backend::Nothing => {
                self.shared.location.trouble.set(Some(Trouble::Nothing));
                page.error(unavailable(Why::SystemNothing));
            },
        }
        self.shared
            .location
            .system_watches
            .borrow_mut()
            .push(SystemWatch {
                id,
                page,
                latest: None,
                told: None,
                _stop: stop,
                #[cfg(target_os = "linux")]
                engines,
            });
        self.shared.changed();
    }
}

impl GeolocationDelegate for LocationGate {
    /// A page asks once: it is told what the place gives, or that no position is available; or,
    /// if the person chose the system's service, what the system answers (rule LS3).
    fn request_position(&self, webview: WebView, request: PositionRequest) {
        if self.source.get() == Source::System {
            return self.ask_the_system(webview, request);
        }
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
    fn start_watch(&self, webview: WebView, watch: PositionWatch) {
        if self.source.get() == Source::System {
            return self.watch_the_system(webview, watch);
        }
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
        let mut watches = self.shared.location.system_watches.borrow_mut();
        let before = watches.len();
        watches.retain(|watch| watch.id != *id);
        // Dropping the watch ended the thread that asked the system. The engine's own source is
        // told too.
        #[cfg(target_os = "linux")]
        if watches.len() != before &&
            let Backend::Engines(delegate) = &*self.backend.borrow()
        {
            delegate.stop_watch(_webview, id);
        }
        #[cfg(not(target_os = "linux"))]
        let _ = before;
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

    /// Where the position comes from (rule LO1). Changing it is as "Stop" for every page that
    /// watches: it is told nothing more (rule LO5). Every document forgets what it was answered
    /// for the location, so that its next request reaches the window again, which asks the
    /// person again for a site that was allowed under the other source. The system is not asked
    /// for anything because of the change (rule LS3).
    pub fn set_source(&self, source: Source) {
        if self.source.get() == source {
            return;
        }
        self.source.set(source);
        for view in &self.views {
            let tab = &view.shared.location;
            tab.watches.replace(Watches::default());
            tab.end_system_watches(&view.webview);
            if let Ok(mut events) = tab.inbox.lock() {
                events.clear();
            }
            tab.trouble.set(None);
            tab.told_none.set(false);
            view.webview
                .reset_permission(PermissionFeature::Geolocation);
        }
        self.follow_location();
    }

    /// Where the position comes from now.
    pub fn source(&self) -> Source {
        self.source.get()
    }

    /// Hands the system's service to the engine: what is asked when the person has chosen the
    /// system's service. A copy of the window has the service of its own system; the tests of
    /// rule LT6 give it a stand-in.
    pub fn set_system_service(&self, service: Arc<dyn SystemService>) {
        *self.backend.borrow_mut() = Backend::Service(service);
    }

    /// Hands the system's service back to what this copy has of its own: Windows' service, or
    /// on Linux the engine's own source (GeoClue). For the self-check, which swaps in a stand-in
    /// and then puts this back to see what the window does with an answer of the engine's own
    /// source.
    pub fn use_this_systems_service(&self) {
        *self.backend.borrow_mut() = Backend::of_this_system();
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

    /// Takes what threads that asked the system have told the window about each page (rule LS4:
    /// why nothing was found), and tells each page that watches what it has not been told yet,
    /// if its tab is the one that is shown and nothing is in front of it (LP3). Called when the
    /// place changes, when the tab that is shown changes, and at the end of every turn of the
    /// engine.
    pub(super) fn follow_location(&self) {
        let system = self.source.get() == Source::System;
        for view in &self.views {
            let tab = &view.shared.location;
            let events = match tab.inbox.lock() {
                Ok(mut events) => std::mem::take(&mut *events),
                Err(_) => Vec::new(),
            };
            // What a thread asked of the system before the person went back to the place is
            // not the window's business any more.
            if !system {
                continue;
            }
            for event in events {
                match event {
                    Event::Answer(found) => tab.trouble.set(found.trouble()),
                    Event::Watch(id, found) => {
                        tab.trouble.set(found.trouble());
                        if let Some(watch) = tab
                            .system_watches
                            .borrow_mut()
                            .iter_mut()
                            .find(|watch| watch.id == id)
                        {
                            watch.latest = Some(found);
                        }
                    },
                }
            }
        }
        let place = self.place.borrow();
        for (index, view) in self.views.iter().enumerate() {
            let tab = &view.shared.location;
            let on_screen = !self.minimised.get() && index == self.active && !tab.covered.get();
            if system {
                if !on_screen {
                    continue;
                }
                for watch in tab.system_watches.borrow_mut().iter_mut() {
                    let Some(found) = watch.latest else {
                        continue;
                    };
                    let now = found.told();
                    if watch.told == Some(now) {
                        continue;
                    }
                    watch.told = Some(now);
                    match now {
                        Told::Position(position) => watch.page.update(data(position)),
                        Told::Unavailable(why) => watch.page.error(unavailable(why)),
                    }
                }
                continue;
            }
            tab.watches
                .borrow_mut()
                .refresh(place.as_ref(), on_screen, |watch, told| match told {
                    Told::Position(position) => watch.update(data(*position)),
                    Told::Unavailable(why) => {
                        tab.told_none.set(true);
                        watch.error(unavailable(*why));
                    },
                });
        }
    }

    /// Whether a page of the tab in front watches the position (`watchPosition`) and has not
    /// stopped: it counts as using the location on each day that it does while a place is chosen
    /// (rule PU3 of `docs/design/ux/permission-prompts.md`), since a place that does not change
    /// gives a watching page nothing new; and with the system's service, while it watches.
    pub fn is_watching(&self) -> bool {
        let tab = &self.view().shared.location;
        !tab.watches.borrow().is_empty() || !tab.system_watches.borrow().is_empty()
    }

    /// Whether the page that is in front was told that no position is available because no
    /// place is chosen, and none is chosen still (rule LQ3): the window says so beside the site
    /// button, and the person can go to Settings. The label does not wait for a click, and it
    /// is gone when a place is chosen or when a new document is loaded. With the system's
    /// service chosen there is nothing to say of the place.
    pub fn told_no_place(&self) -> bool {
        self.source.get() == Source::Place &&
            self.place.borrow().is_none() &&
            self.view().shared.location.told_none.get()
    }

    /// Why the system's service gave the page that is in front no position, the last time it was
    /// asked for it, if it did not (rule LS4): the site button's panel says so, in the words of
    /// the system. None when the setting is the place, when the service gave a position, and
    /// when it was not asked.
    pub fn system_trouble(&self) -> Option<Trouble> {
        if self.source.get() != Source::System {
            return None;
        }
        self.view().shared.location.trouble.get()
    }

    /// For the self-check: makes the engine's own source answer, with the test position that its
    /// preferences name (latitude -37.0675, longitude -12.3111), and not by asking the system.
    /// A page that is told that position got its answer from the engine's own source, which the
    /// window must never reach with the usual value (LT2): the check fails on it.
    pub fn arm_the_engines_own_source(&self) {
        self.servo.set_preference(
            "dom_geolocation_test_position_enabled",
            PrefValue::Bool(true),
        );
    }
}
