// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The sizes and the colours of the window, from `palette.toml`, which is the one place they are
//! written (issue #82; `docs/design/ux/palette.md`).
//!
//! `build.rs` turns the file into the constants and the tables that are included below: the
//! sizes (`TARGET`, `GAP` and the others, in logical pixels), the [`Role`] of every colour, and
//! the colours of each variant. `etc/ci/check_palette.py` reads the same file in the Style check
//! and fails if a pair of text and background is under 4.5 to 1 or a control's edge is under
//! 3 to 1, so no colour is drawn that was not measured.
//!
//! There are four palettes ([`Scheme`]) and three variants: light, dark and high contrast.
//! [`variant`] chooses the variant from what the person asked for on the command line and what
//! the system says ([`System`]); [`Colours::new`] gives the colours of a palette in that variant.
//! High contrast is the same whatever the palette, and, while Windows has a contrast theme on,
//! takes its colours from the theme.

include!(concat!(env!("OUT_DIR"), "/palette.rs"));

/// A colour: red, green, blue, and how much of it is opaque (255 is all of it).
pub type Rgba = [u8; 4];

/// The colours of Windows' own that a contrast theme sets, as `GetSysColor` calls them
/// (`COLOR_WINDOW` and the others). `palette.toml`, [system-colours], says which role takes which.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum SystemColour {
    Window,
    WindowText,
    GrayText,
    Highlight,
    HighlightText,
}

/// How many colours of the system there are.
pub const SYSTEM_COUNT: usize = 5;

/// The values of the system's colours, in the order of [`SystemColour`], red, green and blue.
pub type SystemColours = [[u8; 3]; SYSTEM_COUNT];

/// One of the four palettes of `palette.toml`.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum Scheme {
    #[default]
    Fjord,
    Birch,
    Aurora,
    /// Made for OLED screens: it has a dark variant only, which is drawn when light is asked for.
    Kaamos,
}

impl Scheme {
    pub const ALL: [Scheme; 4] = [Scheme::Fjord, Scheme::Birch, Scheme::Aurora, Scheme::Kaamos];

    /// The words that `--palette` takes.
    pub const NAMES: &'static str = "fjord, birch, aurora or kaamos";

    pub const fn name(self) -> &'static str {
        match self {
            Scheme::Fjord => "fjord",
            Scheme::Birch => "birch",
            Scheme::Aurora => "aurora",
            Scheme::Kaamos => "kaamos",
        }
    }

    pub fn parse(text: &str) -> Option<Scheme> {
        Scheme::ALL.into_iter().find(|scheme| scheme.name() == text)
    }
}

/// One of the three kinds of colours.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Variant {
    Light,
    Dark,
    HighContrast,
}

impl Variant {
    pub const ALL: [Variant; 3] = [Variant::Light, Variant::Dark, Variant::HighContrast];

    /// The name that the file and the command line give it.
    pub const fn name(self) -> &'static str {
        match self {
            Variant::Light => "light",
            Variant::Dark => "dark",
            Variant::HighContrast => "high-contrast",
        }
    }
}

/// What the person asked for with `--colours`: the system's choice (the usual), or one of the
/// variants whatever the system says.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Choice {
    #[default]
    System,
    Variant(Variant),
}

impl Choice {
    /// The words that `--colours` takes.
    pub const NAMES: &'static str = "system, light, dark or high-contrast";

    pub fn parse(text: &str) -> Option<Choice> {
        match text {
            "system" => Some(Choice::System),
            "light" => Some(Choice::Variant(Variant::Light)),
            "dark" => Some(Choice::Variant(Variant::Dark)),
            "high-contrast" => Some(Choice::Variant(Variant::HighContrast)),
            _ => None,
        }
    }
}

/// What the system says about colours, as far as the window can learn it.
///
/// * `dark` is the system's choice between light and dark (Iced reads it, on every system it has
///   a way to ask).
/// * `contrast` is `Some` while a contrast theme is on, with the theme's colours. Only Windows
///   has them (`appearance.rs`); on another system it is `None`, and the high-contrast variant
///   is used only when it is asked for.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct System {
    pub dark: bool,
    pub contrast: Option<SystemColours>,
}

/// Which variant to draw in. A contrast theme of the system wins over light and dark, as it does
/// in every program that follows the system (Microsoft: "Do not confuse contrast themes with
/// light and dark themes"). What the person asked for on the command line wins over all.
pub fn variant(choice: Choice, system: &System) -> Variant {
    match choice {
        Choice::Variant(variant) => variant,
        Choice::System if system.contrast.is_some() => Variant::HighContrast,
        Choice::System if system.dark => Variant::Dark,
        Choice::System => Variant::Light,
    }
}

/// The colours of one variant, ready to be drawn with.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Colours {
    table: [Rgba; ROLE_COUNT],
    high_contrast: bool,
    /// Whether the groups of tabs take their dark colours.
    dark: bool,
}

impl Colours {
    /// The colours of a palette in a variant. For the high-contrast variant, while the system has a contrast
    /// theme on, a role that takes one of the system's colours takes the theme's value of it;
    /// the others, and every role of the other variants, are as `palette.toml` has them.
    pub fn new(scheme: Scheme, variant: Variant, system: &System) -> Colours {
        let mut table = match (variant, scheme) {
            (Variant::HighContrast, _) => HIGH_CONTRAST,
            (Variant::Light, Scheme::Fjord) => FJORD_LIGHT,
            (Variant::Light, Scheme::Birch) => BIRCH_LIGHT,
            (Variant::Light, Scheme::Aurora) => AURORA_LIGHT,
            (Variant::Dark, Scheme::Fjord) => FJORD_DARK,
            (Variant::Dark, Scheme::Birch) => BIRCH_DARK,
            (Variant::Dark, Scheme::Aurora) => AURORA_DARK,
            (_, Scheme::Kaamos) => KAAMOS_DARK,
        };
        if let (Variant::HighContrast, Some(theme)) = (variant, &system.contrast) {
            for role in Role::ALL {
                if let Some((colour, opaque)) = SYSTEM[role as usize] {
                    let [red, green, blue] = theme[colour as usize];
                    table[role as usize] = [red, green, blue, opaque];
                }
            }
        }
        Colours {
            table,
            high_contrast: variant == Variant::HighContrast,
            dark: match variant {
                Variant::HighContrast => false,
                Variant::Dark => true,
                Variant::Light => scheme == Scheme::Kaamos,
            },
        }
    }

    /// Whether these are the colours of high contrast, which keeps every line and face.
    pub fn high_contrast(&self) -> bool {
        self.high_contrast
    }

    pub fn get(&self, role: Role) -> Rgba {
        self.table[role as usize]
    }

    /// The colours of a group of tabs: that of its name and that of its band. `group` counts
    /// them in the order of `palette.toml`.
    pub fn group(&self, group: usize) -> [Rgba; 2] {
        let table = if self.dark {
            &GROUPS_DARK
        } else {
            &GROUPS_LIGHT
        };
        table[group].1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLACK_THEME: SystemColours = [
        [0, 0, 0],       // Window
        [255, 255, 255], // WindowText
        [63, 242, 63],   // GrayText
        [26, 235, 255],  // Highlight
        [0, 0, 0],       // HighlightText
    ];

    #[test]
    fn the_roles_are_the_names_of_the_file() {
        let names: Vec<&str> = Role::ALL.iter().map(|role| role.name()).collect();
        assert_eq!(names.len(), ROLE_COUNT);
        assert!(names.contains(&"background"));
        assert!(names.contains(&"ring"));
        for (index, role) in Role::ALL.iter().enumerate() {
            assert_eq!(*role as usize, index, "the table is indexed by the role");
        }
        let mut sorted = names.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), names.len(), "no name is twice");
    }

    #[test]
    fn the_sizes_are_what_the_file_says() {
        // Checked when this is compiled, since the sizes are constants.
        const { assert!(TARGET >= 24.0, "WCAG 2.2, success criterion 2.5.8") };
        const { assert!(RING_WIDTH >= 2.0) };
        const { assert!(CHROME_HEIGHT > 0) };
    }

    #[test]
    fn the_system_chooses_when_nothing_is_asked() {
        let light = System::default();
        let dark = System {
            dark: true,
            contrast: None,
        };
        let contrast = System {
            dark: true,
            contrast: Some(BLACK_THEME),
        };
        assert_eq!(variant(Choice::System, &light), Variant::Light);
        assert_eq!(variant(Choice::System, &dark), Variant::Dark);
        // A contrast theme is not a dark theme: it wins.
        assert_eq!(variant(Choice::System, &contrast), Variant::HighContrast);
    }

    #[test]
    fn what_is_asked_for_wins_over_the_system() {
        let contrast = System {
            dark: true,
            contrast: Some(BLACK_THEME),
        };
        assert_eq!(
            variant(Choice::Variant(Variant::Light), &contrast),
            Variant::Light
        );
        assert_eq!(
            variant(Choice::Variant(Variant::HighContrast), &System::default()),
            Variant::HighContrast
        );
    }

    #[test]
    fn the_words_of_the_command_line() {
        assert_eq!(Choice::parse("system"), Some(Choice::System));
        for variant in Variant::ALL {
            assert_eq!(
                Choice::parse(variant.name()),
                Some(Choice::Variant(variant))
            );
        }
        assert_eq!(Choice::parse("blue"), None);
        assert_eq!(Choice::default(), Choice::System);
    }

    #[test]
    fn each_variant_is_its_own_table() {
        let none = System::default();
        let light = Colours::new(Scheme::Fjord, Variant::Light, &none);
        let dark = Colours::new(Scheme::Fjord, Variant::Dark, &none);
        let high = Colours::new(Scheme::Fjord, Variant::HighContrast, &none);
        assert_ne!(light.get(Role::Background), dark.get(Role::Background));
        assert_ne!(light.get(Role::Background), high.get(Role::Background));
        // Every palette that has a light variant draws it unlike its dark one.
        for scheme in [Scheme::Fjord, Scheme::Birch, Scheme::Aurora] {
            let light = Colours::new(scheme, Variant::Light, &none);
            let dark = Colours::new(scheme, Variant::Dark, &none);
            for role in [Role::Background, Role::Text] {
                assert_ne!(light.get(role), dark.get(role), "{scheme:?}");
            }
        }
        // High contrast wins over every palette, Kaamos is dark whatever is asked, and no two
        // palettes look alike.
        for scheme in Scheme::ALL {
            assert_eq!(Colours::new(scheme, Variant::HighContrast, &none), high);
            assert_eq!(Scheme::parse(scheme.name()), Some(scheme));
        }
        assert_eq!(
            Colours::new(Scheme::Kaamos, Variant::Light, &none),
            Colours::new(Scheme::Kaamos, Variant::Dark, &none)
        );
        assert_eq!(
            Colours::new(Scheme::Kaamos, Variant::Light, &none).get(Role::Background),
            [0, 0, 0, 255]
        );
        for variant in [Variant::Light, Variant::Dark] {
            let mut backgrounds: Vec<[Rgba; 2]> = Scheme::ALL
                .into_iter()
                .map(|scheme| {
                    let colours = Colours::new(scheme, variant, &none);
                    [colours.get(Role::Background), colours.get(Role::Ring)]
                })
                .collect();
            backgrounds.sort_unstable();
            backgrounds.dedup();
            assert_eq!(backgrounds.len(), Scheme::ALL.len());
        }
        assert_eq!(Scheme::default(), Scheme::Fjord);
        assert_eq!(Scheme::parse("Fjord"), None);
        // The selection is the accent, partly opaque.
        assert_eq!(light.get(Role::Selection), [0x1a, 0x63, 0xd6, 64]);
        // The system's colours are used only for the high-contrast variant.
        let themed = System {
            dark: false,
            contrast: Some([[1, 2, 3]; SYSTEM_COUNT]),
        };
        assert_eq!(Colours::new(Scheme::Fjord, Variant::Light, &themed), light);
        assert_eq!(Colours::new(Scheme::Fjord, Variant::Dark, &themed), dark);
    }

    #[test]
    fn the_groups_take_the_colours_of_light_or_dark() {
        use crate::tab::group::Colour;
        let none = System::default();
        for colour in Colour::ALL {
            let name = colour.word().to_lowercase();
            assert_eq!(GROUPS_LIGHT[colour as usize].0, name);
            assert_eq!(GROUPS_DARK[colour as usize].0, name);
        }
        let of = |scheme, variant| Colours::new(scheme, variant, &none).group(0);
        assert_eq!(of(Scheme::Fjord, Variant::Light), GROUPS_LIGHT[0].1);
        assert_eq!(of(Scheme::Fjord, Variant::Dark), GROUPS_DARK[0].1);
        assert_eq!(of(Scheme::Kaamos, Variant::Light), GROUPS_DARK[0].1);
    }

    #[test]
    fn a_contrast_theme_of_the_system_gives_its_colours() {
        let themed = System {
            dark: false,
            contrast: Some([
                [10, 11, 12],
                [200, 201, 202],
                [90, 91, 92],
                [30, 31, 32],
                [40, 41, 42],
            ]),
        };
        let colours = Colours::new(Scheme::Fjord, Variant::HighContrast, &themed);
        assert_eq!(colours.get(Role::Background), [10, 11, 12, 255]);
        assert_eq!(colours.get(Role::Text), [200, 201, 202, 255]);
        assert_eq!(colours.get(Role::DisabledText), [90, 91, 92, 255]);
        assert_eq!(colours.get(Role::ButtonHover), [30, 31, 32, 255]);
        assert_eq!(colours.get(Role::ButtonActiveText), [40, 41, 42, 255]);
        // The selection is the text colour, partly opaque, so that the text is read through it.
        let [red, green, blue, opaque] = colours.get(Role::Selection);
        assert_eq!([red, green, blue], [200, 201, 202]);
        assert!(opaque > 0 && opaque < 255);
    }

    #[test]
    fn every_role_has_a_colour_of_the_system() {
        // palette.toml, [system-colours]: so that no role stays as it was while a theme is on.
        for role in Role::ALL {
            assert!(SYSTEM[role as usize].is_some(), "{}", role.name());
        }
    }

    #[test]
    fn without_the_systems_colours_the_fallback_is_used() {
        let colours = Colours::new(Scheme::Fjord, Variant::HighContrast, &System::default());
        assert_eq!(colours.get(Role::Background), HIGH_CONTRAST[0]);
    }
}
