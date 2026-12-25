// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The question itself: its lines (section 3.1 and 3.3 of
//! `docs/design/ux/permission-prompts.md`, rules PQ4 and PQ5), the half second that the two
//! answers that allow wait (rule PQ10), and, in the tests, the question as a machine that takes
//! one key or click at a time (section 11.3, rules PK1 to PK9).

use super::kind::{Form, Kind};
use super::location::System;
use super::world::{Answer, GUARD_MS};
use crate::strings::permission as words;

/// What the question says: the label that stands beside the site button, the lines, the three
/// answers, and the line under them (rule PQ4). Nothing that a site wrote is in it: only its
/// host, which the browser knows for itself.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Question {
    pub form: Form,
    pub host: String,
    /// "Use your location?"
    pub label: &'static str,
    /// The lines above the answers: the sentence, then the second line of the two kinds that
    /// have one, then the line that an allowance was taken back, then the line for a private
    /// window.
    pub lines: Vec<String>,
    /// "You can change your answer later, in Site information."
    pub change: &'static str,
    /// The weeks that "Always allow" holds without use, for its tooltip.
    pub weeks: u32,
}

impl Question {
    /// The question for these kinds, put by the page of `host`. `taken_back` is the number of
    /// weeks after which an earlier allowance was taken back, if it was (rule PU6).
    pub fn new(kinds: &[Kind], host: &str, private: bool, taken_back: Option<u32>) -> Question {
        Question::for_place(kinds, host, private, taken_back, None)
    }

    /// The same, with the place that the person chose as it is shown (rule LQ1), which the second
    /// line of the question for the location names. Without one, that line says that none is
    /// chosen (rule LQ2). The place changes nothing in the question of any other kind.
    pub fn for_place(
        kinds: &[Kind],
        host: &str,
        private: bool,
        taken_back: Option<u32>,
        place: Option<&str>,
    ) -> Question {
        Question::for_source(kinds, host, private, taken_back, place, None)
    }

    /// The same, when the position comes from the system's location service (rule LS2 of
    /// `docs/design/location.md`): the second line of the question for the location says so, in
    /// the words of the system (`system` is `Some`), and the place does not come into it (rule
    /// LO4: no source stands in for another). With `None` it is the line of the place.
    pub fn for_source(
        kinds: &[Kind],
        host: &str,
        private: bool,
        taken_back: Option<u32>,
        place: Option<&str>,
        system: Option<System>,
    ) -> Question {
        let form = Form::of(kinds);
        let more_location = match (system, place) {
            (Some(System::Windows), _) => words::Q_MORE_LOCATION_WINDOWS.to_owned(),
            (Some(System::Linux), _) => words::Q_MORE_LOCATION_LINUX.to_owned(),
            (None, Some(place)) => words::fill(words::Q_MORE_LOCATION_PLACE, &[("place", place)]),
            (None, None) => words::Q_MORE_LOCATION_NONE.to_owned(),
        };
        let (label, sentence, more) = match form {
            Form::One(Kind::Location) => (
                words::Q_LABEL_LOCATION,
                words::Q_SENTENCE_LOCATION,
                Some(more_location),
            ),
            Form::One(Kind::Camera) => (words::Q_LABEL_CAMERA, words::Q_SENTENCE_CAMERA, None),
            Form::One(Kind::Microphone) => (
                words::Q_LABEL_MICROPHONE,
                words::Q_SENTENCE_MICROPHONE,
                None,
            ),
            Form::CameraMicrophone => (
                words::Q_LABEL_CAMERA_MICROPHONE,
                words::Q_SENTENCE_CAMERA_MICROPHONE,
                None,
            ),
            Form::One(Kind::Notifications) => (
                words::Q_LABEL_NOTIFICATIONS,
                words::Q_SENTENCE_NOTIFICATIONS,
                Some(words::Q_MORE_NOTIFICATIONS.to_owned()),
            ),
            Form::One(Kind::Clipboard) => (
                words::Q_LABEL_CLIPBOARD,
                words::Q_SENTENCE_CLIPBOARD,
                Some(words::Q_MORE_CLIPBOARD.to_owned()),
            ),
        };
        let mut lines = vec![words::fill(sentence, &[("host", host)])];
        lines.extend(more);
        if let Some(weeks) = taken_back {
            lines.push(words::fill(
                words::Q_TAKEN_BACK,
                &[("weeks", &weeks.to_string())],
            ));
        }
        if private {
            lines.push(words::Q_PRIVATE.to_owned());
        }
        Question {
            form,
            host: host.to_owned(),
            label,
            lines,
            change: words::Q_CHANGE,
            weeks: taken_back.unwrap_or(super::world::TAKE_BACK_WEEKS),
        }
    }

    /// The same, with the weeks that the tooltip of "Always allow" names (rule PS3).
    pub fn with_weeks(mut self, weeks: u32) -> Question {
        self.weeks = weeks;
        self
    }

    /// The first line: the sentence that names the host.
    pub fn sentence(&self) -> &str {
        &self.lines[0]
    }

    /// What the question is called and described for an assistive tool (rule PS2): the label is
    /// its name; the sentence and the last line are its description.
    pub fn description(&self) -> String {
        format!("{} {}", self.sentence(), self.change)
    }

    /// What a screen reader is told when the question opens, without the keyboard moving (rule
    /// PS1).
    pub fn said_when_opened(&self) -> String {
        words::fill(words::SAID_QUESTION, &[("sentence", self.sentence())])
    }

    /// What an answer says it remembers: the tooltip, and the description (rule PS3).
    pub fn tip(&self, answer: Answer) -> String {
        match answer {
            Answer::Block => words::TIP_BLOCK.to_owned(),
            Answer::Once => words::fill(words::TIP_ONCE, &[("host", &self.host)]),
            Answer::Always => words::fill(words::TIP_ALWAYS, &[("weeks", &self.weeks.to_string())]),
        }
    }

    /// What is said after an answer, without the keyboard moving (rule PS4).
    pub fn said_after(&self, answer: Answer) -> String {
        let row = match self.form {
            Form::One(kind) => kind.row().to_owned(),
            Form::CameraMicrophone => {
                format!("{}; {}", Kind::Camera.row(), Kind::Microphone.row())
            },
        };
        let template = match answer {
            Answer::Block => words::SAID_BLOCK,
            Answer::Once => words::SAID_ONCE,
            Answer::Always => words::SAID_ALWAYS,
        };
        words::fill(template, &[("host", &self.host), ("row", &row)])
    }

    /// What is said when the question is closed without an answer (rule PS4).
    pub fn said_closed(&self) -> String {
        words::fill(words::SAID_NOT_NOW, &[("host", &self.host)])
    }
}

/// What a press on an answer came to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Pressed {
    /// The answer is given.
    Answered(Answer),
    /// Too soon after the question appeared: nothing happened, and the half second starts again
    /// from this press (rule PQ10).
    Dropped,
}

/// The question as it is open: when the first picture showed it, so that the half second can be
/// kept, and how many presses it dropped.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Open {
    /// `None` until a picture has shown the question.
    seen_at: Option<u64>,
    dropped: u32,
}

impl Open {
    /// A question that no picture has shown yet: its half second has not started.
    pub fn new() -> Open {
        Open::default()
    }

    /// A picture that shows the question was made at `now`, in milliseconds: the first one
    /// starts the half second (rule PQ10).
    pub fn seen(&mut self, now: u64) {
        self.seen_at.get_or_insert(now);
    }

    /// The question appears again, because its tab or its window came to the front: the half
    /// second starts again, with the next picture that shows it (rule PQ10).
    pub fn shown_again(&mut self) {
        self.seen_at = None;
    }

    /// A click or a key press on an answer. "Block" acts at once: refusing cannot harm. The two
    /// that allow do nothing until half a second after the first picture that showed the
    /// question, and the half second starts again from a press that came in it.
    pub fn press(&mut self, answer: Answer, now: u64) -> Pressed {
        if answer.allows() && !self.waited(now) {
            self.dropped += 1;
            self.seen_at = self.seen_at.map(|_| now);
            return Pressed::Dropped;
        }
        Pressed::Answered(answer)
    }

    /// Whether a click on the page closes the question: not in the half second, so that the
    /// second click of a double click does not take away a question that the first one brought
    /// up (rule PK9). The click reaches the page either way.
    pub fn click_elsewhere_closes(&self, now: u64) -> bool {
        self.waited(now)
    }

    /// Whether the question has been seen for half a second at `now`.
    fn waited(&self, now: u64) -> bool {
        self.seen_at
            .is_some_and(|at| now.saturating_sub(at) >= GUARD_MS)
    }

    /// How many presses were dropped.
    pub fn dropped(&self) -> u32 {
        self.dropped
    }
}

/// The answer after this one, going round the three (rule PK4): `back` for Shift+Tab. The
/// sentence is not in the round, so from nothing Tab goes to the first and Shift+Tab to the
/// last.
pub fn next_answer(from: Option<Answer>, back: bool) -> Answer {
    let count = Answer::ALL.len() as isize;
    let index = match from {
        Some(answer) => Answer::ALL.iter().position(|a| *a == answer).unwrap_or(0) as isize,
        None => {
            return if back {
                Answer::ALL[Answer::ALL.len() - 1]
            } else {
                Answer::ALL[0]
            };
        },
    };
    let step = if back { -1 } else { 1 };
    Answer::ALL[(index + step).rem_euclid(count) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(kinds: &[Kind], host: &str, private: bool, taken_back: bool) -> Vec<String> {
        Question::new(kinds, host, private, taken_back.then_some(8)).lines
    }

    /// Section 3.1: the three drawings, line by line.
    #[test]
    fn the_three_questions_of_the_drawings_say_what_the_drawings_say() {
        let q = Question::new(&[Kind::Location], "example.org", false, None);
        assert_eq!(q.label, "Use your location?");
        assert_eq!(
            q.lines,
            [
                "example.org wants to know your location.",
                "You have not chosen a place yet. If you allow this, it will be told that your location is not known, until you choose a place in Settings."
            ]
        );
        let q = Question::for_place(
            &[Kind::Location],
            "example.org",
            false,
            None,
            Some("Tampere, Finland"),
        );
        assert_eq!(
            q.lines,
            [
                "example.org wants to know your location.",
                "It will be told the place you chose: Tampere, Finland. You can change the place in Settings."
            ]
        );
        assert_eq!(
            q.change,
            "You can change your answer later, in Site information."
        );

        let q = Question::new(&[Kind::Notifications], "mail.example.org", true, None);
        assert_eq!(q.label, "Show notifications?");
        assert_eq!(
            q.lines,
            [
                "mail.example.org wants to show you notifications.",
                "They can appear while you are looking at another tab.",
                "In a private window, your answer is forgotten when the last private window is closed."
            ]
        );

        let q = Question::new(
            &[Kind::Camera, Kind::Microphone],
            "meet.example.net",
            false,
            Some(8),
        );
        assert_eq!(q.label, "Use your camera and microphone?");
        assert_eq!(
            q.lines,
            [
                "meet.example.net wants to use your camera and microphone.",
                "You allowed this before. It was taken back after 8 weeks without use."
            ]
        );
    }

    /// Section 3.3: the label, the first line and the second line of every kind.
    #[test]
    fn the_table_of_the_kinds_is_the_one_of_section_3_3() {
        let table: [(&[Kind], &str, &str, Option<&str>); 6] = [
            (
                &[Kind::Location],
                "Use your location?",
                "example.org wants to know your location.",
                Some(
                    "You have not chosen a place yet. If you allow this, it will be told that your location is not known, until you choose a place in Settings.",
                ),
            ),
            (
                &[Kind::Camera],
                "Use your camera?",
                "example.org wants to use your camera.",
                None,
            ),
            (
                &[Kind::Microphone],
                "Use your microphone?",
                "example.org wants to use your microphone.",
                None,
            ),
            (
                &[Kind::Camera, Kind::Microphone],
                "Use your camera and microphone?",
                "example.org wants to use your camera and microphone.",
                None,
            ),
            (
                &[Kind::Notifications],
                "Show notifications?",
                "example.org wants to show you notifications.",
                Some("They can appear while you are looking at another tab."),
            ),
            (
                &[Kind::Clipboard],
                "Read your clipboard?",
                "example.org wants to read your clipboard.",
                Some("The clipboard holds what you last copied, in any program."),
            ),
        ];
        for (kinds, label, first, second) in table {
            let q = Question::new(kinds, "example.org", false, None);
            assert_eq!(q.label, label);
            assert_eq!(q.lines[0], first);
            assert_eq!(q.lines.get(1).map(String::as_str), second);
            assert_eq!(q.lines.len(), 1 + usize::from(second.is_some()));
        }
    }

    /// Section 12: what a screen reader is given, for the question for the location.
    #[test]
    fn the_question_has_the_names_and_descriptions_of_section_12() {
        let q = Question::new(&[Kind::Location], "example.org", false, None);
        assert_eq!(
            q.description(),
            "example.org wants to know your location. You can change your answer later, in Site information."
        );
        assert_eq!(
            q.said_when_opened(),
            "example.org wants to know your location. Press F6 to answer."
        );
        assert_eq!(
            q.tip(Answer::Block),
            "Refuses this now and on later visits, until you change it."
        );
        assert_eq!(
            q.tip(Answer::Once),
            "Allows this in this tab, until you close the tab or leave example.org."
        );
        assert_eq!(
            q.tip(Answer::Always),
            "Allows this now and on later visits. It is taken back if it is not used for 8 weeks."
        );
        assert_eq!(
            q.said_after(Answer::Once),
            "Allowed this time for example.org: Use your location."
        );
        assert_eq!(
            q.said_closed(),
            "Question closed for example.org. Nothing was remembered."
        );
        assert_eq!(
            lines(&[Kind::Location], "example.org", false, true).len(),
            3,
            "the sentence, the place, and the allowance that was taken back"
        );
    }

    #[test]
    fn the_three_answers_are_the_words_of_the_ux_direction_and_none_is_chosen() {
        let words: Vec<&str> = Answer::ALL.iter().map(|answer| answer.words()).collect();
        assert_eq!(words, ["Block", "Allow this time", "Always allow"]);
        // Rule PQ11: only the two that allow wait.
        assert_eq!(Answer::ALL.map(Answer::allows), [false, true, true]);
    }

    // ---------- the question from the keyboard (section 11.3) ----------

    /// Where the keyboard is, in the model of section 11.3.
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum Place {
        Page,
        Address,
        SiteButton,
        Sentence,
        Answer(Answer),
    }

    impl Place {
        fn in_question(self) -> bool {
            matches!(self, Place::Sentence | Place::Answer(_))
        }

        fn name(self) -> String {
            match self {
                Place::Page => "the page".to_owned(),
                Place::Address => "the address field".to_owned(),
                Place::SiteButton => "the site button".to_owned(),
                Place::Sentence => "question: the sentence".to_owned(),
                Place::Answer(answer) => format!("question: {}", answer.words()),
            }
        }
    }

    /// A question whose first picture was made at `now`.
    fn seen_at(now: u64) -> Open {
        let mut open = Open::new();
        open.seen(now);
        open
    }

    /// The question as a machine that takes one key or click at a time, as the specification's
    /// model did. `Open` is the part the window uses as well.
    struct Run {
        open: bool,
        focus: Place,
        before: Option<Place>,
        at: u64,
        shown: Open,
        outcome: Option<String>,
        remembered: Option<Answer>,
        page_got: Vec<String>,
    }

    impl Run {
        fn begin(focus: Place) -> Run {
            Run {
                open: true,
                focus,
                before: None,
                at: 0,
                shown: seen_at(0),
                outcome: None,
                remembered: None,
                page_got: Vec::new(),
            }
        }

        fn enter(&mut self) {
            if !self.focus.in_question() {
                self.before = Some(self.focus);
            }
            self.focus = Place::Sentence;
        }

        fn close(&mut self, outcome: &str, remembered: Option<Answer>) {
            self.open = false;
            self.outcome = Some(outcome.to_owned());
            self.remembered = remembered;
            if self.focus.in_question() {
                self.focus = self.before.unwrap_or(Place::Page);
            }
        }

        fn choose(&mut self, answer: Answer) {
            match self.shown.press(answer, self.at) {
                Pressed::Dropped => {},
                Pressed::Answered(answer) => {
                    self.close(&format!("answered: {}", answer.words()), Some(answer));
                },
            }
        }

        fn press(&mut self, step: &str, after: u64) {
            self.at += after;
            let in_question = self.open && self.focus.in_question();
            if let Some(target) = step.strip_prefix("click: ") {
                match target {
                    "the page" => {
                        // Rule PK9: the click is passed on.
                        self.page_got.push("a click".to_owned());
                        if self.open && self.shown.click_elsewhere_closes(self.at) {
                            self.close("closed without an answer", None);
                        }
                        self.focus = Place::Page;
                    },
                    "the site button" | "the label" => {
                        if self.open {
                            self.enter();
                        }
                    },
                    name => {
                        let answer = Answer::ALL
                            .into_iter()
                            .find(|answer| answer.words() == name)
                            .expect("an answer");
                        if self.open {
                            self.choose(answer);
                        }
                    },
                }
                return;
            }
            match step {
                "F6" => {
                    // Rule PK2: the page, the question, the toolbar, and round again.
                    self.focus = match self.focus {
                        Place::Page if self.open => {
                            self.enter();
                            self.focus
                        },
                        Place::Page => Place::Address,
                        _ if in_question => Place::Address,
                        _ => Place::Page,
                    };
                },
                "Tab" | "Shift+Tab" => {
                    let back = step == "Shift+Tab";
                    match self.focus {
                        Place::Sentence => {
                            self.focus = Place::Answer(next_answer(None, back));
                        },
                        Place::Answer(answer) if in_question => {
                            self.focus = Place::Answer(next_answer(Some(answer), back));
                        },
                        Place::Page => self.page_got.push(step.to_owned()),
                        Place::Address if back => self.focus = Place::SiteButton,
                        Place::SiteButton if !back => self.focus = Place::Address,
                        _ => {},
                    }
                },
                "Enter" | "Space" => match self.focus {
                    Place::Answer(answer) if in_question => self.choose(answer),
                    // On the sentence, Enter and Space do nothing (rule PK3).
                    Place::Sentence => {},
                    Place::SiteButton => {
                        if self.open {
                            self.enter();
                        }
                    },
                    Place::Page => self.page_got.push(step.to_owned()),
                    _ => {},
                },
                "Escape" => {
                    if in_question {
                        self.close("closed without an answer", None);
                    } else if self.focus == Place::Page {
                        self.page_got.push(step.to_owned());
                    }
                },
                other => {
                    if self.focus == Place::Page {
                        self.page_got.push(other.to_owned());
                    }
                },
            }
        }

        fn play(steps: &[(&str, u64)], start: Place) -> Run {
            let mut run = Run::begin(start);
            for (step, after) in steps {
                run.press(step, *after);
            }
            run
        }
    }

    /// The seventeen runs of the table in section 11.3.
    #[test]
    fn the_seventeen_runs_of_the_question_from_the_keyboard() {
        const D: u64 = 700;
        struct Want {
            open: bool,
            outcome: Option<&'static str>,
            focus: &'static str,
            got: usize,
            dropped: u32,
            remembered: Option<Answer>,
        }
        type Case = (&'static str, Vec<(&'static str, u64)>, Place, Want);
        let runs: Vec<Case> = vec![
            (
                "Goes on typing in the page",
                vec![("h", D), ("e", D), ("Enter", D)],
                Place::Page,
                Want {
                    open: true,
                    outcome: None,
                    focus: "the page",
                    got: 3,
                    dropped: 0,
                    remembered: None,
                },
            ),
            (
                "Presses Escape while focus is in the page",
                vec![("Escape", D)],
                Place::Page,
                Want {
                    open: true,
                    outcome: None,
                    focus: "the page",
                    got: 1,
                    dropped: 0,
                    remembered: None,
                },
            ),
            (
                "Goes to the question with F6 and reads it",
                vec![("F6", D)],
                Place::Page,
                Want {
                    open: true,
                    outcome: None,
                    focus: "question: the sentence",
                    got: 0,
                    dropped: 0,
                    remembered: None,
                },
            ),
            (
                "Blocks",
                vec![("F6", D), ("Tab", D), ("Enter", D)],
                Place::Page,
                Want {
                    open: false,
                    outcome: Some("answered: Block"),
                    focus: "the page",
                    got: 0,
                    dropped: 0,
                    remembered: Some(Answer::Block),
                },
            ),
            (
                "Allows this time",
                vec![("F6", D), ("Tab", D), ("Tab", D), ("Space", D)],
                Place::Page,
                Want {
                    open: false,
                    outcome: Some("answered: Allow this time"),
                    focus: "the page",
                    got: 0,
                    dropped: 0,
                    remembered: Some(Answer::Once),
                },
            ),
            (
                "Allows always, going backwards with Shift+Tab",
                vec![("F6", D), ("Shift+Tab", D), ("Enter", D)],
                Place::Page,
                Want {
                    open: false,
                    outcome: Some("answered: Always allow"),
                    focus: "the page",
                    got: 0,
                    dropped: 0,
                    remembered: Some(Answer::Always),
                },
            ),
            (
                "Goes round the three answers and back to the first",
                vec![("F6", D), ("Tab", D), ("Tab", D), ("Tab", D), ("Tab", D)],
                Place::Page,
                Want {
                    open: true,
                    outcome: None,
                    focus: "question: Block",
                    got: 0,
                    dropped: 0,
                    remembered: None,
                },
            ),
            (
                "Closes the question with Escape",
                vec![("F6", D), ("Escape", D)],
                Place::Page,
                Want {
                    open: false,
                    outcome: Some("closed without an answer"),
                    focus: "the page",
                    got: 0,
                    dropped: 0,
                    remembered: None,
                },
            ),
            (
                "Passes through the question to the toolbar and back to the page",
                vec![("F6", D), ("F6", D), ("F6", D)],
                Place::Page,
                Want {
                    open: true,
                    outcome: None,
                    focus: "the page",
                    got: 0,
                    dropped: 0,
                    remembered: None,
                },
            ),
            (
                "Comes from the address field: Shift+Tab to the site button, Enter, then blocks",
                vec![("Shift+Tab", D), ("Enter", D), ("Tab", D), ("Enter", D)],
                Place::Address,
                Want {
                    open: false,
                    outcome: Some("answered: Block"),
                    focus: "the site button",
                    got: 0,
                    dropped: 0,
                    remembered: Some(Answer::Block),
                },
            ),
            (
                "Presses Enter on the sentence",
                vec![("F6", D), ("Enter", D)],
                Place::Page,
                Want {
                    open: true,
                    outcome: None,
                    focus: "question: the sentence",
                    got: 0,
                    dropped: 0,
                    remembered: None,
                },
            ),
            (
                "Double-clicks on the page as the question appears, with the pointer where \"Allow this time\" comes up",
                vec![("click: Allow this time", 200)],
                Place::Page,
                Want {
                    open: true,
                    outcome: None,
                    focus: "the page",
                    got: 0,
                    dropped: 1,
                    remembered: None,
                },
            ),
            (
                "Clicks \"Allow this time\" twice in quick succession, then once more after a pause",
                vec![
                    ("click: Allow this time", 200),
                    ("click: Allow this time", 300),
                    ("click: Allow this time", 900),
                ],
                Place::Page,
                Want {
                    open: false,
                    outcome: Some("answered: Allow this time"),
                    focus: "the page",
                    got: 0,
                    dropped: 2,
                    remembered: Some(Answer::Once),
                },
            ),
            (
                "Clicks \"Block\" a fifth of a second after the question appears",
                vec![("click: Block", 200)],
                Place::Page,
                Want {
                    open: false,
                    outcome: Some("answered: Block"),
                    focus: "the page",
                    got: 0,
                    dropped: 0,
                    remembered: Some(Answer::Block),
                },
            ),
            (
                "Clicks on the page two seconds after the question appears",
                vec![("click: the page", 2000)],
                Place::Page,
                Want {
                    open: false,
                    outcome: Some("closed without an answer"),
                    focus: "the page",
                    got: 1,
                    dropped: 0,
                    remembered: None,
                },
            ),
            (
                "Clicks on the page a fifth of a second after the question appears",
                vec![("click: the page", 200)],
                Place::Page,
                Want {
                    open: true,
                    outcome: None,
                    focus: "the page",
                    got: 1,
                    dropped: 0,
                    remembered: None,
                },
            ),
            (
                "Clicks the label beside the site button, then presses Tab and Enter",
                vec![("click: the label", D), ("Tab", D), ("Enter", D)],
                Place::Page,
                Want {
                    open: false,
                    outcome: Some("answered: Block"),
                    focus: "the page",
                    got: 0,
                    dropped: 0,
                    remembered: Some(Answer::Block),
                },
            ),
        ];
        assert_eq!(runs.len(), 17);
        for (number, (who, steps, start, want)) in runs.iter().enumerate() {
            let end = Run::play(steps, *start);
            let at = format!("row {}: {who}", number + 1);
            assert_eq!(end.open, want.open, "{at}");
            assert_eq!(end.outcome.as_deref(), want.outcome, "{at}");
            assert_eq!(end.focus.name(), want.focus, "{at}");
            assert_eq!(end.page_got.len(), want.got, "{at}");
            assert_eq!(end.shown.dropped(), want.dropped, "{at}");
            // Rule PK5: nothing is remembered without a press on an answer.
            assert_eq!(end.remembered, want.remembered, "{at}");
        }
    }

    /// Rule PQ10: the half second counts from the first picture that shows the question, not
    /// from the request, and a later picture does not move it.
    #[test]
    fn the_half_second_starts_with_the_first_picture() {
        let mut open = Open::new();
        assert_eq!(open.press(Answer::Once, 2000), Pressed::Dropped);
        assert!(!open.click_elsewhere_closes(2000));
        // A press on a question that nobody has seen does not start the half second either.
        assert_eq!(open.press(Answer::Always, 9000), Pressed::Dropped);
        open.seen(10_000);
        open.seen(10_400);
        assert!(open.click_elsewhere_closes(10_500));
        assert_eq!(
            open.press(Answer::Once, 10_500),
            Pressed::Answered(Answer::Once)
        );
        // One that appears again waits for its picture again.
        open.shown_again();
        assert_eq!(open.press(Answer::Once, 20_000), Pressed::Dropped);
    }

    /// Rule PK4: Tab visits the answers in the order in which they stand, and comes round.
    #[test]
    fn tab_goes_round_the_answers_in_the_order_they_stand() {
        let mut seen = Vec::new();
        for count in 1..=4 {
            let steps: Vec<(&str, u64)> = std::iter::once(("F6", 700))
                .chain(std::iter::repeat_n(("Tab", 700), count - 1))
                .collect();
            seen.push(Run::play(&steps, Place::Page).focus.name());
        }
        assert_eq!(
            seen,
            [
                "question: the sentence",
                "question: Block",
                "question: Allow this time",
                "question: Always allow"
            ]
        );
        assert_eq!(
            Run::play(
                &[("F6", 700), ("Tab", 700), ("Shift+Tab", 700)],
                Place::Page
            )
            .focus
            .name(),
            "question: Always allow"
        );
    }

    /// Rule PQ10: the half second starts again from a dropped press, and "Block" acts at once.
    #[test]
    fn the_two_answers_that_allow_wait_half_a_second_and_block_does_not() {
        let mut open = seen_at(1000);
        assert_eq!(open.press(Answer::Once, 1200), Pressed::Dropped);
        // The half second now runs from 1200.
        assert_eq!(open.press(Answer::Always, 1600), Pressed::Dropped);
        assert_eq!(
            open.press(Answer::Always, 2100),
            Pressed::Answered(Answer::Always)
        );
        assert_eq!(open.dropped(), 2);
        let mut open = seen_at(1000);
        assert_eq!(
            open.press(Answer::Block, 1000),
            Pressed::Answered(Answer::Block)
        );
        // A question that appears again, because its tab came to the front, waits again.
        let mut open = seen_at(0);
        open.shown_again();
        open.seen(5000);
        assert_eq!(open.press(Answer::Once, 5100), Pressed::Dropped);
        assert!(!seen_at(0).click_elsewhere_closes(499));
        assert!(seen_at(0).click_elsewhere_closes(500));
    }
}
