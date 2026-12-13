// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a site can ask for, and what the engine's own list of kinds comes to (sections 3.3 and
//! 3.4 of `docs/design/ux/permission-prompts.md`, rules PQ3, PQ6 and PQ12).

use crate::strings::permission as words;

/// A thing that a site can ask the person for, in the order of the panel's rows (rule PL1).
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Kind {
    Location,
    Camera,
    Microphone,
    Notifications,
    Clipboard,
}

impl Kind {
    /// Every kind, in the order of the rows of the panel.
    pub const ALL: [Kind; 5] = [
        Kind::Location,
        Kind::Camera,
        Kind::Microphone,
        Kind::Notifications,
        Kind::Clipboard,
    ];

    /// The name that the model of the specification gives it.
    pub fn id(self) -> &'static str {
        match self {
            Kind::Location => "location",
            Kind::Camera => "camera",
            Kind::Microphone => "microphone",
            Kind::Notifications => "notifications",
            Kind::Clipboard => "clipboard",
        }
    }

    /// The setting that decides whether a site may ask for it at all (section 16).
    pub fn setting(self) -> &'static str {
        match self {
            Kind::Location => "permissions.location",
            Kind::Camera => "permissions.camera",
            Kind::Microphone => "permissions.microphone",
            Kind::Notifications => "permissions.notifications",
            Kind::Clipboard => "permissions.clipboard_read",
        }
    }

    /// The beginning of the panel's row for it: "Use your location".
    pub fn row(self) -> &'static str {
        match self {
            Kind::Location => words::ROW_LOCATION,
            Kind::Camera => words::ROW_CAMERA,
            Kind::Microphone => words::ROW_MICROPHONE,
            Kind::Notifications => words::ROW_NOTIFICATIONS,
            Kind::Clipboard => words::ROW_CLIPBOARD,
        }
    }

    /// The kind that a row of the panel (or of the list of answers) is for.
    pub fn of_row(row: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|kind| kind.row() == row)
    }

    /// The word for it as it stands in the label that follows a blocked request: "Location".
    pub fn what(self) -> &'static str {
        match self {
            Kind::Location => "Location",
            Kind::Camera => "Camera",
            Kind::Microphone => "Microphone",
            Kind::Notifications => "Notifications",
            Kind::Clipboard => "Clipboard",
        }
    }

    /// Whether each read needs a click or key press just before it, also when it is allowed
    /// (rules PA5 and PG9).
    pub fn needs_gesture_each_time(self) -> bool {
        self == Kind::Clipboard
    }

    /// Whether the thing has a state of being in use (rule PI1).
    pub fn can_be_in_use(self) -> bool {
        matches!(self, Kind::Location | Kind::Camera | Kind::Microphone)
    }

    /// Whether it can be started only while the tab is in front (rule PA5).
    pub fn starts_only_in_front(self) -> bool {
        matches!(self, Kind::Camera | Kind::Microphone)
    }
}

/// The form of a question: one kind, or the camera and the microphone asked for together (rule
/// PQ6).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Form {
    One(Kind),
    CameraMicrophone,
}

impl Form {
    /// The form of a question for these kinds.
    pub fn of(kinds: &[Kind]) -> Form {
        if kinds.len() == 2 && kinds.contains(&Kind::Camera) && kinds.contains(&Kind::Microphone) {
            Form::CameraMicrophone
        } else {
            Form::One(kinds.first().copied().unwrap_or(Kind::Location))
        }
    }

    /// The word for it in "{what} blocked": "Camera and microphone".
    pub fn what(self) -> &'static str {
        match self {
            Form::One(kind) => kind.what(),
            Form::CameraMicrophone => "Camera and microphone",
        }
    }
}

/// The kinds of the engine's own list (`PermissionFeature` in
/// `components/shared/embedder/lib.rs`), which is a type of the engine's crate that the parts
/// that need no engine cannot name. `engine.rs` turns one into the other.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Feature {
    Geolocation,
    Notifications,
    Push,
    Midi,
    Camera,
    Microphone,
    Speaker,
    DeviceInfo,
    BackgroundSync,
    Bluetooth,
    PersistentStorage,
    ScreenWakeLock,
    Gamepad,
}

/// What the component does with a request for a kind of the engine's list (section 3.4).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Route {
    /// The kind has a question.
    Ask(Kind),
    /// Allowed without a question.
    Allow,
    /// Refused without a question.
    Refuse,
}

impl Feature {
    /// Every kind of the engine's list: thirteen.
    pub const ALL: [Feature; 13] = [
        Feature::Geolocation,
        Feature::Camera,
        Feature::Microphone,
        Feature::Notifications,
        Feature::DeviceInfo,
        Feature::ScreenWakeLock,
        Feature::Push,
        Feature::BackgroundSync,
        Feature::PersistentStorage,
        Feature::Midi,
        Feature::Speaker,
        Feature::Bluetooth,
        Feature::Gamepad,
    ];

    /// The row of the table in section 3.4 for this kind.
    pub fn route(self) -> Route {
        match self {
            Feature::Geolocation => Route::Ask(Kind::Location),
            Feature::Camera => Route::Ask(Kind::Camera),
            Feature::Microphone => Route::Ask(Kind::Microphone),
            Feature::Notifications => Route::Ask(Kind::Notifications),
            // The names of cameras and microphones are given only to a page that is allowed one
            // of them. None is offered in this build (rule PQ3), so this is refused.
            Feature::DeviceInfo => Route::Refuse,
            // It keeps the screen from dimming and gives the page nothing. The window is the
            // one tab that is in front, so there is nothing more to look at here.
            Feature::ScreenWakeLock => Route::Allow,
            Feature::Push |
            Feature::BackgroundSync |
            Feature::PersistentStorage |
            Feature::Midi |
            Feature::Speaker |
            Feature::Bluetooth |
            Feature::Gamepad => Route::Refuse,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Section 3.4: the engine's list has thirteen kinds, four have a question, one is allowed
    /// without one and the other eight are refused without one.
    #[test]
    fn the_table_of_what_the_engine_can_ask_is_the_one_of_section_3_4() {
        assert_eq!(Feature::ALL.len(), 13);
        let asked: Vec<Kind> = Feature::ALL
            .iter()
            .filter_map(|feature| match feature.route() {
                Route::Ask(kind) => Some(kind),
                _ => None,
            })
            .collect();
        assert_eq!(
            asked,
            [
                Kind::Location,
                Kind::Camera,
                Kind::Microphone,
                Kind::Notifications
            ]
        );
        let allowed: Vec<Feature> = Feature::ALL
            .into_iter()
            .filter(|feature| feature.route() == Route::Allow)
            .collect();
        assert_eq!(allowed, [Feature::ScreenWakeLock]);
        let refused = Feature::ALL
            .into_iter()
            .filter(|feature| feature.route() == Route::Refuse)
            .count();
        assert_eq!(refused, 8);
        // No two entries are the same kind.
        for (index, feature) in Feature::ALL.iter().enumerate() {
            assert!(!Feature::ALL[..index].contains(feature));
        }
    }

    /// Section 3.3: the words of every kind, row by row.
    #[test]
    fn the_rows_of_the_table_of_kinds_name_the_panels_rows() {
        let rows: Vec<&str> = Kind::ALL.iter().map(|kind| kind.row()).collect();
        assert_eq!(
            rows,
            [
                "Use your location",
                "Use your camera",
                "Use your microphone",
                "Show notifications",
                "Read your clipboard"
            ]
        );
        for kind in Kind::ALL {
            assert_eq!(Kind::of_row(kind.row()), Some(kind));
        }
        assert_eq!(Kind::of_row("Use your toaster"), None);
        let in_use: Vec<Kind> = Kind::ALL
            .into_iter()
            .filter(|kind| kind.can_be_in_use())
            .collect();
        assert_eq!(in_use, [Kind::Location, Kind::Camera, Kind::Microphone]);
    }

    #[test]
    fn the_camera_and_the_microphone_asked_for_together_are_one_form() {
        assert_eq!(
            Form::of(&[Kind::Camera, Kind::Microphone]),
            Form::CameraMicrophone
        );
        assert_eq!(
            Form::of(&[Kind::Microphone, Kind::Camera]),
            Form::CameraMicrophone
        );
        assert_eq!(Form::of(&[Kind::Camera]), Form::One(Kind::Camera));
        assert_eq!(Form::CameraMicrophone.what(), "Camera and microphone");
    }
}
