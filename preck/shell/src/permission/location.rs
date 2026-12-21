// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a page that is allowed to know the location is told (issue #372, rules LP1 to LP5 of
//! `docs/design/location.md`): the place that the person chose, the position that it comes to,
//! and a page that watches.
//!
//! Nothing here is sent anywhere, and nothing here finds anything: a [`Place`] is read from the
//! window's own settings (LO2). `engine/location.rs` hands what this says to the engine, and
//! nothing here knows the engine, so the tables of the document (its sections 5.3 and 5.5) are
//! tests of this file, which `cargo test -p preck-shell --no-default-features` runs.
//!
//! Since issue #376 the position can also come from the system's own location service (rule LO1,
//! [`Source`]). What such a service answers is [`Found`]; the window asks it through a
//! [`SystemService`] and only as rule LS3 says, and a stand-in for it ([`StandIn`]) is what the
//! tests of rule LT6 supply.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Where a position comes from (rule LO1 of `docs/design/location.md`): the setting
/// `location.source`.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Source {
    /// A place that the person chose (the usual value, rule LO2): nothing is sent to find it.
    #[default]
    Place,
    /// The location service of the system the browser runs on (rule LS1): the person turned it
    /// on.
    System,
}

impl Source {
    /// The stored value of the setting.
    pub fn id(self) -> &'static str {
        match self {
            Source::Place => "place",
            Source::System => "system",
        }
    }

    /// The source that a stored value names, if it names one.
    pub fn from_id(id: &str) -> Option<Source> {
        match id {
            "place" => Some(Source::Place),
            "system" => Some(Source::System),
            _ => None,
        }
    }
}

/// The system that the window runs on, as far as the system's location service goes (rule LS2:
/// the words differ by system). Other systems have no such service in this browser, and the
/// setting is not shown on them.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum System {
    Windows,
    Linux,
}

impl System {
    /// The system that this copy of the browser was built for, if it has a service to ask.
    pub fn this() -> Option<System> {
        if cfg!(windows) {
            Some(System::Windows)
        } else if cfg!(target_os = "linux") {
            Some(System::Linux)
        } else {
            None
        }
    }
}

/// What the system's location service answered when it was asked (rules LS3 and LS4). It is the
/// system's answer and nothing else: nothing stands in for it (rule LO4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Found {
    /// A position, as the system gave it.
    Position(Position),
    /// The system does not let this program use the location (rule LS4): the person turned the
    /// service off for it, or for the computer.
    Refused,
    /// The system's service is on and found no position.
    Nothing,
}

/// The system's location service, as the engine asks it. Asked from a thread of its own: the
/// call may take as long as the system takes. It is asked only when a page that is allowed under
/// the source `system` asks for a position (rule LS3): never when the browser starts, when the
/// setting is changed, or to see whether it would work. The window never looks at Wi-Fi
/// networks itself (LS3); the service is the system's.
pub trait SystemService: Send + Sync {
    /// Asks once for the position of this computer.
    fn find(&self, high_accuracy: bool) -> Found;
}

/// A stand-in for the system's service, for the tests of rule LT6: it answers what it was told to
/// and counts how often it was asked.
#[derive(Debug)]
pub struct StandIn {
    answer: Mutex<Found>,
    asked: AtomicUsize,
}

impl StandIn {
    /// A stand-in that answers `answer`.
    pub fn answering(answer: Found) -> StandIn {
        StandIn {
            answer: Mutex::new(answer),
            asked: AtomicUsize::new(0),
        }
    }

    /// What it answers from now on.
    pub fn answer_with(&self, answer: Found) {
        *self.answer.lock().expect("the stand-in's lock") = answer;
    }

    /// How often it was asked: a service that nothing asked was never reached (rule LS3).
    pub fn asked(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }
}

impl SystemService for StandIn {
    fn find(&self, _high_accuracy: bool) -> Found {
        self.asked.fetch_add(1, Ordering::SeqCst);
        *self.answer.lock().expect("the stand-in's lock")
    }
}

/// How accurate a town from the list is told to be, in metres (LP4).
pub const LIST_ACCURACY: f64 = 10_000.0;

/// The least accurate that a typed place is told to be, in metres (LP4): nothing typed claims to
/// be closer than this.
pub const LEAST_ACCURACY: f64 = 100.0;

/// How many decimals of a typed number are kept, and told (LP2).
pub const KEPT_DECIMALS: u8 = 3;

/// A degree of latitude, in metres, as the document's tables work it out.
const METRES_IN_A_DEGREE: f64 = 111_320.0;

/// How a place was given, which decides how accurate it is told to be (LP4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Given {
    /// A town from the list in the build.
    List,
    /// Coordinates typed in, kept with this many decimals: the fewest of the two numbers.
    Typed { decimals: u8 },
}

/// The place that the person chose (LP1): a name, which is the town as the list names it or the
/// two numbers as they are kept, and a point.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    name: String,
    latitude: f64,
    longitude: f64,
    given: Given,
}

impl Place {
    /// A town from the list in the build, with the point that the list has for it.
    pub fn from_list(name: impl Into<String>, latitude: f64, longitude: f64) -> Self {
        Place {
            name: name.into(),
            latitude,
            longitude,
            given: Given::List,
        }
    }

    /// Coordinates that were typed in, as they are kept (LP2): `name` is the two numbers as they
    /// are shown, and `decimals` the fewest decimals of the two. No more than
    /// [`KEPT_DECIMALS`] are counted.
    pub fn typed(name: impl Into<String>, latitude: f64, longitude: f64, decimals: u8) -> Self {
        Place {
            name: name.into(),
            latitude,
            longitude,
            given: Given::Typed {
                decimals: decimals.min(KEPT_DECIMALS),
            },
        }
    }

    /// The name that the place is shown under: the town, or the two numbers as they are kept.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The place as the question for the location names it (rule LQ1): a town as the list names
    /// it, and typed coordinates with their numbers named, since two bare numbers in a sentence
    /// do not say which is which.
    pub fn shown(&self) -> String {
        match (self.given, self.name.split_once(", ")) {
            (Given::Typed { .. }, Some((latitude, longitude))) => {
                format!("latitude {latitude}, longitude {longitude}")
            },
            _ => self.name.clone(),
        }
    }

    /// How the place was given.
    pub fn given(&self) -> Given {
        self.given
    }

    /// How accurate the place is told to be, in metres (LP4). A town from the list is accurate
    /// to 10 km. Typed coordinates are as accurate as their last decimal that is kept: half a
    /// step of that decimal, both ways, as a distance on the ground, and never closer than
    /// 100 m.
    pub fn accuracy(&self) -> f64 {
        match self.given {
            Given::List => LIST_ACCURACY,
            Given::Typed { decimals } => {
                let half_step = 0.5 * 10f64.powi(-i32::from(decimals));
                (half_step * METRES_IN_A_DEGREE * std::f64::consts::SQRT_2)
                    .ceil()
                    .max(LEAST_ACCURACY)
            },
        }
    }

    /// What a page that is allowed is told (LP3): the point and how accurate it is, and nothing
    /// else, not even the name. A `-0` is told as `0`.
    pub fn position(&self) -> Position {
        Position {
            latitude: self.latitude + 0.0,
            longitude: self.longitude + 0.0,
            accuracy: self.accuracy(),
        }
    }
}

/// A position as a page is given it. It has no height, direction or speed: they are not told
/// (LP3).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Position {
    pub latitude: f64,
    pub longitude: f64,
    /// In metres.
    pub accuracy: f64,
}

/// Why no position is available.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Why {
    /// No place has been chosen (LP5).
    NoPlace,
    /// The system does not let this program use the location (LS4).
    SystemRefused,
    /// The system's service found no position (LS4).
    SystemNothing,
}

impl Why {
    /// The words that go with the error, which the page may read. They name nobody and say
    /// nothing of the person's computer.
    pub fn message(self) -> &'static str {
        match self {
            Why::NoPlace => "No place has been chosen.",
            Why::SystemRefused => "The system does not let this program use the location.",
            Why::SystemNothing => "The system found no position.",
        }
    }
}

impl Found {
    /// What a page is told of what the system answered: its position, or that no position is
    /// available (rules LO4 and LS4). Nothing stands in for a service that gives nothing.
    pub fn told(self) -> Told {
        match self {
            Found::Position(position) => Told::Position(position),
            Found::Refused => Told::Unavailable(Why::SystemRefused),
            Found::Nothing => Told::Unavailable(Why::SystemNothing),
        }
    }

    /// What the person is told in the site button's panel (rule LS4), if the system gave no
    /// position.
    pub fn trouble(self) -> Option<Trouble> {
        match self {
            Found::Position(_) => None,
            Found::Refused => Some(Trouble::Refused),
            Found::Nothing => Some(Trouble::Nothing),
        }
    }
}

/// Why the system's service gave a page no position, as the site button's panel says it (rule
/// LS4).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Trouble {
    /// The system does not let this program use the location.
    Refused,
    /// The system's service is on and found no position.
    Nothing,
}

/// What a page is told when it asks for the location, or is told again (LP3, LP5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Told {
    Position(Position),
    Unavailable(Why),
}

/// What a page that is allowed is told with this place, or with none: the answer that no
/// position is available (LP5). Nothing is guessed from the time zone, the language, the
/// keyboard or the internet address.
pub fn told(place: Option<&Place>) -> Told {
    match place {
        Some(place) => Told::Position(place.position()),
        None => Told::Unavailable(Why::NoPlace),
    }
}

/// The pages that watch (`watchPosition`), each with what it was told last. `K` names a watch, as
/// the engine does; `H` is what is used to tell it something.
///
/// A watch is told once it is on screen, and again each time that what it would be told differs
/// from what it was told last, when it is on screen (LP3). While it is not on screen it is told
/// nothing: that is a tab that is behind, and a tab that shows Settings or another page of the
/// window for the moment. The engine does not drop what a watch is sent while its tab is behind
/// (its documents are always visible), so the window is the one that holds it back.
pub struct Watches<K, H> {
    list: Vec<Watch<K, H>>,
}

struct Watch<K, H> {
    key: K,
    handle: H,
    /// What it was told last; none until it has been told something.
    last: Option<Told>,
}

impl<K, H> Default for Watches<K, H> {
    fn default() -> Self {
        Watches { list: Vec::new() }
    }
}

impl<K: PartialEq, H> Watches<K, H> {
    /// A page starts to watch. It has been told nothing; [`Watches::refresh`] tells it when its
    /// tab is on screen. A watch with the same key is replaced.
    pub fn start(&mut self, key: K, handle: H) {
        self.stop(&key);
        self.list.push(Watch {
            key,
            handle,
            last: None,
        });
    }

    /// The page stops watching: nothing more is kept of it.
    pub fn stop(&mut self, key: &K) {
        self.list.retain(|watch| watch.key != *key);
    }

    /// Tells each watch what it has not been told yet, if the tab is on screen: `tell` is called
    /// with the watch and what it is told. Nothing is told when the tab is not on screen, and
    /// nothing again when nothing has changed.
    pub fn refresh(
        &mut self,
        place: Option<&Place>,
        on_screen: bool,
        mut tell: impl FnMut(&H, &Told),
    ) {
        if !on_screen {
            return;
        }
        let now = told(place);
        for watch in &mut self.list {
            if watch.last != Some(now) {
                watch.last = Some(now);
                tell(&watch.handle, &now);
            }
        }
    }

    /// How many pages watch.
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// Whether no page watches.
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tampere() -> Place {
        Place::from_list("Tampere, Finland", 61.4978, 23.761)
    }

    fn lima() -> Place {
        Place::from_list("Lima, Peru", -12.0464, -77.0428)
    }

    fn position(latitude: f64, longitude: f64, accuracy: f64) -> Told {
        Told::Position(Position {
            latitude,
            longitude,
            accuracy,
        })
    }

    // ---------- section 5.3: what a site is told (LT1) ----------

    /// Rule LQ1: the question names a town as the list does, and typed numbers with their names.
    #[test]
    fn the_question_names_a_town_as_the_list_does_and_typed_numbers_with_their_names() {
        assert_eq!(tampere().shown(), "Tampere, Finland");
        let typed = Place::typed("61.498, 23.761", 61.498, 23.761, 3);
        assert_eq!(typed.shown(), "latitude 61.498, longitude 23.761");
        let negative = Place::typed("-12.046, -77.043", -12.046, -77.043, 3);
        assert_eq!(negative.shown(), "latitude -12.046, longitude -77.043");
    }

    /// Row 1: a town from the list.
    #[test]
    fn a_town_is_told_as_the_list_has_it_and_accurate_to_ten_kilometres() {
        assert_eq!(told(Some(&tampere())), position(61.4978, 23.761, 10_000.0));
    }

    /// Row 2: coordinates with three decimals.
    #[test]
    fn three_decimals_are_accurate_to_a_hundred_metres() {
        let place = Place::typed("61.498, 23.761", 61.498, 23.761, 3);
        assert_eq!(told(Some(&place)), position(61.498, 23.761, 100.0));
    }

    /// Row 3: the coarser of the two numbers decides.
    #[test]
    fn the_coarser_number_decides_how_accurate_a_typed_place_is() {
        let place = Place::typed("-33.9, 18.42", -33.9, 18.42, 1);
        assert_eq!(told(Some(&place)), position(-33.9, 18.42, 7872.0));
    }

    /// Row 4: whole degrees.
    #[test]
    fn whole_degrees_are_accurate_to_78716_metres() {
        let place = Place::typed("61, 24", 61.0, 24.0, 0);
        assert_eq!(told(Some(&place)), position(61.0, 24.0, 78_716.0));
    }

    /// Row 5: no place is chosen.
    #[test]
    fn with_no_place_no_position_is_available() {
        assert_eq!(told(None), Told::Unavailable(Why::NoPlace));
        assert_eq!(Why::NoPlace.message(), "No place has been chosen.");
    }

    /// The figures of section 5.4 for the accuracy of what is typed: none, one, two, three and
    /// more decimals.
    #[test]
    fn typed_accuracy_by_decimals() {
        let accuracy = |decimals| Place::typed("x", 1.0, 1.0, decimals).accuracy();
        assert_eq!(accuracy(0), 78_716.0);
        assert_eq!(accuracy(1), 7872.0);
        assert_eq!(accuracy(2), 788.0);
        assert_eq!(accuracy(3), 100.0);
        // No more than three decimals are kept, and none claims to be closer than 100 m.
        assert_eq!(accuracy(4), 100.0);
        assert_eq!(accuracy(9), 100.0);
    }

    /// LP3: the name, the height, the direction and the speed are not told. A position holds
    /// the point and its accuracy and nothing else.
    #[test]
    fn a_position_holds_the_point_and_the_accuracy_only() {
        let Position {
            latitude,
            longitude,
            accuracy,
        } = tampere().position();
        assert_eq!((latitude, longitude, accuracy), (61.4978, 23.761, 10_000.0));
    }

    /// Section 5.4: `-0` is not `0` for a page that reads the number.
    #[test]
    fn a_negative_zero_is_told_as_zero() {
        let place = Place::typed("-0.000, -0", -0.0, -0.0, 0);
        let position = place.position();
        assert!(position.latitude.is_sign_positive());
        assert!(position.longitude.is_sign_positive());
    }

    /// LP3: everybody who chose the same town is told the same point.
    #[test]
    fn the_same_town_is_the_same_point() {
        assert_eq!(told(Some(&tampere())), told(Some(&tampere())));
    }

    // ---------- section 5.5: a page that watches (LT1) ----------

    /// What the pages of a test were told, in order, as the number of the watch and the answer.
    #[derive(Default)]
    struct Heard(Vec<(u32, Told)>);

    impl Heard {
        fn refresh(
            &mut self,
            watches: &mut Watches<u32, u32>,
            place: Option<&Place>,
            on_screen: bool,
        ) -> Vec<Told> {
            let mut now = Vec::new();
            watches.refresh(place, on_screen, |handle, told| {
                now.push(*told);
                self.0.push((*handle, *told));
            });
            now
        }
    }

    /// The first table of section 5.5, step by step. The tab going behind and coming to the
    /// front again is `on_screen` false and true.
    #[test]
    fn a_page_that_watches_is_told_as_section_5_5_says() {
        let mut watches = Watches::default();
        let mut heard = Heard::default();
        let tampere = tampere();
        let lima = lima();

        // 1. A page starts to watch. The place is Tampere, Finland.
        watches.start(1, 1);
        assert_eq!(
            heard.refresh(&mut watches, Some(&tampere), true),
            vec![position(61.4978, 23.761, 10_000.0)]
        );
        // 2. Its tab goes behind and comes to the front again: nothing.
        assert!(
            heard
                .refresh(&mut watches, Some(&tampere), false)
                .is_empty()
        );
        assert!(heard.refresh(&mut watches, Some(&tampere), true).is_empty());
        // 3. The person changes the place to Lima while the tab is behind: nothing.
        assert!(heard.refresh(&mut watches, Some(&lima), false).is_empty());
        assert!(heard.refresh(&mut watches, Some(&lima), false).is_empty());
        // 4. The tab comes to the front.
        assert_eq!(
            heard.refresh(&mut watches, Some(&lima), true),
            vec![position(-12.0464, -77.0428, 10_000.0)]
        );
        // 5. It comes to the front once more: nothing.
        assert!(heard.refresh(&mut watches, Some(&lima), true).is_empty());
        // 6. The person removes the place while the page is on screen.
        assert_eq!(
            heard.refresh(&mut watches, None, true),
            vec![Told::Unavailable(Why::NoPlace)]
        );
        // 7. Nothing changes, and the tab comes to the front once more: nothing.
        assert!(heard.refresh(&mut watches, None, false).is_empty());
        assert!(heard.refresh(&mut watches, None, true).is_empty());
        // 8. The person chooses Tampere again, and the page is on screen.
        assert_eq!(
            heard.refresh(&mut watches, Some(&tampere), true),
            vec![position(61.4978, 23.761, 10_000.0)]
        );
        assert_eq!(heard.0.len(), 4);
    }

    /// LP3: a page that starts to watch while its tab is behind is told when the tab is on
    /// screen, and not before.
    #[test]
    fn a_watch_that_starts_behind_is_told_when_on_screen() {
        let mut watches = Watches::default();
        let mut heard = Heard::default();
        let tampere = tampere();
        watches.start(1, 1);
        assert!(
            heard
                .refresh(&mut watches, Some(&tampere), false)
                .is_empty()
        );
        assert_eq!(heard.refresh(&mut watches, Some(&tampere), true).len(), 1);
    }

    /// A place that changes and changes back while the tab is behind tells the page nothing:
    /// what it would be told is what it was told.
    #[test]
    fn a_place_changed_and_changed_back_tells_nothing() {
        let mut watches = Watches::default();
        let mut heard = Heard::default();
        let (tampere, lima) = (tampere(), lima());
        watches.start(1, 1);
        heard.refresh(&mut watches, Some(&tampere), true);
        heard.refresh(&mut watches, Some(&lima), false);
        heard.refresh(&mut watches, Some(&tampere), false);
        assert!(heard.refresh(&mut watches, Some(&tampere), true).is_empty());
    }

    /// With no place, a page that watches is told that no position is available, once (LP5).
    #[test]
    fn a_watch_with_no_place_is_told_once_that_nothing_is_available() {
        let mut watches = Watches::default();
        let mut heard = Heard::default();
        watches.start(1, 1);
        assert_eq!(
            heard.refresh(&mut watches, None, true),
            vec![Told::Unavailable(Why::NoPlace)]
        );
        assert!(heard.refresh(&mut watches, None, true).is_empty());
    }

    /// `stop_watch` forgets the watch: nothing more is told to it, and the others go on.
    #[test]
    fn a_watch_that_is_stopped_is_forgotten() {
        let mut watches = Watches::default();
        let mut heard = Heard::default();
        let (tampere, lima) = (tampere(), lima());
        watches.start(1, 1);
        watches.start(2, 2);
        heard.refresh(&mut watches, Some(&tampere), true);
        watches.stop(&1);
        assert_eq!(watches.len(), 1);
        let told = heard.refresh(&mut watches, Some(&lima), true);
        assert_eq!(told.len(), 1);
        assert_eq!(heard.0.last().map(|(handle, _)| *handle), Some(2));
        watches.stop(&2);
        assert!(watches.is_empty());
        assert!(heard.refresh(&mut watches, Some(&tampere), true).is_empty());
    }

    /// A watch is told on its own: a page that starts later is told what the place is, and the
    /// one that was told already is not told again.
    #[test]
    fn each_watch_is_told_on_its_own() {
        let mut watches = Watches::default();
        let mut heard = Heard::default();
        let tampere = tampere();
        watches.start(1, 1);
        heard.refresh(&mut watches, Some(&tampere), true);
        watches.start(2, 2);
        heard.refresh(&mut watches, Some(&tampere), true);
        assert_eq!(
            heard
                .0
                .iter()
                .map(|(handle, _)| *handle)
                .collect::<Vec<_>>(),
            vec![1, 2]
        );
    }
}
