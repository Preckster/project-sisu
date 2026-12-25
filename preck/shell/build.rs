// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Turns `palette.toml`, the one place where the sizes and the colours of the window are written,
//! into Rust, which `src/look.rs` includes. The same file is read by `etc/ci/check_palette.py`,
//! so the window cannot be drawn in a colour that the check has not measured.
//!
//! The file is a small part of TOML (its own comments say which), so this reads it line by line
//! and needs no crate. A mistake in the file stops the build with a message that names the line.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

include!("src/version_text.rs");

/// The names a `[system-colours]` value may use. `src/look.rs` has the enum of the same names.
const SYSTEM_NAMES: [&str; 5] = [
    "Window",
    "WindowText",
    "GrayText",
    "Highlight",
    "HighlightText",
];
/// The tables of the palettes, and the constant each becomes.
const PALETTES: [(&str, &str); 7] = [
    ("fjord-light", "FJORD_LIGHT"),
    ("fjord-dark", "FJORD_DARK"),
    ("birch-light", "BIRCH_LIGHT"),
    ("birch-dark", "BIRCH_DARK"),
    ("aurora-light", "AURORA_LIGHT"),
    ("aurora-dark", "AURORA_DARK"),
    ("kaamos-dark", "KAAMOS_DARK"),
];

type Table = Vec<(String, String)>;

fn main() {
    println!("cargo:rerun-if-changed=palette.toml");
    println!("cargo:rerun-if-changed=build.rs");
    let manifest =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("cargo sets the manifest directory"));
    let text = fs::read_to_string(manifest.join("palette.toml")).expect("palette.toml can be read");
    let tables = read(&text);
    let code = write(&tables);
    let out = PathBuf::from(env::var("OUT_DIR").expect("cargo sets the output directory"));
    fs::write(out.join("palette.rs"), code).expect("the output directory can be written");
    write_version(&manifest, &out);
    keep_zlib_names_local(&manifest);
    delay_the_window_system(&manifest);
}

/// On Linux the program exports none of zlib's names, which the system's libraries would take for
/// the C zlib's (issue #1251, the file says why).
fn keep_zlib_names_local(manifest: &Path) {
    if env::var("CARGO_CFG_TARGET_OS").expect("cargo sets the target") != "linux" ||
        env::var("CARGO_CFG_TARGET_ENV").expect("cargo sets the target") == "ohos"
    {
        return;
    }
    let script = manifest.join("../../etc/zlib-names-local.ver");
    println!("cargo:rerun-if-changed={}", script.display());
    println!(
        "cargo:rustc-link-arg-bins=-Wl,--version-script={}",
        script.display()
    );
}

/// As a content process the program is not to load the window system, so on Windows the
/// libraries of the list are loaded at the first call into them, and a content process makes none.
fn delay_the_window_system(manifest: &Path) {
    // The target's values: the script itself is built for the host.
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let list = manifest.join("../process/window_system_libraries.txt");
    println!("cargo:rerun-if-changed={}", list.display());
    for library in fs::read_to_string(&list)
        .expect("the list of the window system's libraries can be read")
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
    {
        println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{library}");
    }
    println!("cargo:rustc-link-arg-bins=delayimp.lib");
}

/// What git prints for `arguments` in the package's directory, if there is git and a repository.
fn git(manifest: &Path, arguments: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .current_dir(manifest)
        .args(arguments)
        .output()
        .ok()
        .filter(|output| output.status.success())?;
    let text = String::from_utf8(output.stdout).ok()?.trim().to_owned();
    (!text.is_empty()).then_some(text)
}

/// The version that the program shows (`src/version.rs`, issue #963).
fn write_version(manifest: &Path, out: &Path) {
    println!("cargo:rerun-if-changed=src/version_text.rs");
    println!("cargo:rerun-if-env-changed=PRECK_RELEASE_TAG");
    // The files that git writes when another commit is checked out or made. Only those that are
    // there: cargo runs the script every time for one that is not.
    let branch = git(manifest, &["symbolic-ref", "-q", "HEAD"]);
    for name in ["HEAD", "logs/HEAD"].into_iter().chain(branch.as_deref()) {
        if let Some(path) = git(manifest, &["rev-parse", "--git-path", name]) &&
            manifest.join(&path).exists()
        {
            println!("cargo:rerun-if-changed={path}");
        }
    }
    let number = env::var("CARGO_PKG_VERSION").expect("cargo sets the version");
    let release_tag = env::var("PRECK_RELEASE_TAG").ok();
    let commit = git(manifest, &["rev-parse", "--short=10", "HEAD"]);
    let version = version_text(&number, release_tag.as_deref(), commit.as_deref());
    fs::write(
        out.join("version.rs"),
        format!("const VERSION: &str = {version:?};\n"),
    )
    .expect("the output directory can be written");
}

/// The tables of the file, with the names and the values of each in the order written. A value is
/// kept as written, without its quotes; a list is kept with its brackets and is not looked at
/// (only the check reads the pairs).
fn read(text: &str) -> HashMap<String, Table> {
    let mut tables: HashMap<String, Table> = HashMap::new();
    let mut current: Option<String> = None;
    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[') {
            let name = name
                .strip_suffix(']')
                .unwrap_or_else(|| panic!("palette.toml line {number}: a table name needs a ]"));
            tables.entry(name.to_string()).or_default();
            current = Some(name.to_string());
            continue;
        }
        let (name, value) = line
            .split_once('=')
            .unwrap_or_else(|| panic!("palette.toml line {number}: expected `name = value`"));
        let table = current
            .as_ref()
            .unwrap_or_else(|| panic!("palette.toml line {number}: a value before any table"));
        let name = name.trim().to_string();
        let value = value.trim();
        let value = if let Some(quoted) = value.strip_prefix('"') {
            let end = quoted.find('"').unwrap_or_else(|| {
                panic!("palette.toml line {number}: a string needs a closing quote")
            });
            quoted[..end].to_string()
        } else if value.starts_with('[') {
            value.to_string()
        } else {
            value.split('#').next().unwrap_or("").trim().to_string()
        };
        let entries = tables.get_mut(table).expect("the table was made above");
        if entries.iter().any(|(existing, _)| *existing == name) {
            panic!("palette.toml line {number}: {name} is in [{table}] twice");
        }
        entries.push((name, value));
    }
    tables
}

fn camel(name: &str) -> String {
    name.split('_')
        .map(|word| {
            let mut letters = word.chars();
            letters
                .next()
                .map(|first| first.to_uppercase().chain(letters).collect::<String>())
                .unwrap_or_default()
        })
        .collect()
}

/// "#RRGGBB" or "#RRGGBBAA" as four bytes.
fn colour(table: &str, name: &str, text: &str) -> [u8; 4] {
    let digits = text.strip_prefix('#').unwrap_or("");
    if !(digits.len() == 6 || digits.len() == 8) || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        panic!("palette.toml: [{table}] {name} = {text:?} is not \"#RRGGBB\" or \"#RRGGBBAA\"");
    }
    let byte =
        |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).expect("the digits were checked");
    [
        byte(0),
        byte(2),
        byte(4),
        if digits.len() == 8 { byte(6) } else { 255 },
    ]
}

/// One table of colours, in the order of the roles.
fn write_variant(
    code: &mut String,
    table: &str,
    constant: &str,
    roles: &[&String],
    colour_of: impl Fn(&String) -> [u8; 4],
) {
    writeln!(
        code,
        "\n/// The colours of the {table} variant, red, green, blue and how much of it is opaque."
    )
    .unwrap();
    writeln!(code, "pub const {constant}: [Rgba; ROLE_COUNT] = [").unwrap();
    for role in roles {
        let [red, green, blue, alpha] = colour_of(role);
        writeln!(code, "    [{red}, {green}, {blue}, {alpha}], // {role}").unwrap();
    }
    code.push_str("];\n");
}

fn write(tables: &HashMap<String, Table>) -> String {
    let get = |name: &str| -> &Table {
        tables
            .get(name)
            .unwrap_or_else(|| panic!("palette.toml has no [{name}]"))
    };
    let mut code = String::from("// Written by build.rs from palette.toml. Do not edit.\n\n");

    for (name, value) in get("sizes") {
        let constant = name.to_uppercase();
        if value.contains('.') {
            let number: f32 = value.parse().unwrap_or_else(|_| {
                panic!("palette.toml: [sizes] {name} = {value} is not a number")
            });
            writeln!(code, "pub const {constant}: f32 = {number:?};").unwrap();
        } else {
            let number: u32 = value.parse().unwrap_or_else(|_| {
                panic!("palette.toml: [sizes] {name} = {value} is not a whole number")
            });
            writeln!(code, "pub const {constant}: u32 = {number};").unwrap();
        }
    }

    for (name, value) in get("fixed") {
        let constant = name.to_uppercase();
        let [red, green, blue, alpha] = colour("fixed", name, value);
        writeln!(
            code,
            "pub const {constant}: [u8; 4] = [{red}, {green}, {blue}, {alpha}];"
        )
        .unwrap();
    }

    let roles: Vec<&String> = get("roles").iter().map(|(name, _)| name).collect();
    writeln!(
        code,
        "\n/// The number of colours of a variant.\npub const ROLE_COUNT: usize = {};",
        roles.len()
    )
    .unwrap();
    code.push_str("\n/// What a colour of the window is for. `palette.toml`, [roles], has one line for each.\n");
    code.push_str("#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]\npub enum Role {\n");
    for role in &roles {
        writeln!(code, "    {},", camel(role)).unwrap();
    }
    code.push_str("}\n\nimpl Role {\n    /// Every role, in the order of the file.\n");
    writeln!(code, "    pub const ALL: [Role; ROLE_COUNT] = [").unwrap();
    for role in &roles {
        writeln!(code, "        Role::{},", camel(role)).unwrap();
    }
    code.push_str("    ];\n\n    /// The name the file gives it.\n    pub const fn name(self) -> &'static str {\n        match self {\n");
    for role in &roles {
        writeln!(code, "            Role::{} => {role:?},", camel(role)).unwrap();
    }
    code.push_str("        }\n    }\n}\n");

    for (table, constant) in PALETTES {
        let colours = get(table);
        write_variant(&mut code, table, constant, &roles, |role| {
            let (_, taken) = get("roles")
                .iter()
                .find(|(name, _)| name == role)
                .expect("the role is from this table");
            let (name, percent) = taken.split_once('@').unwrap_or((taken, "100"));
            let (_, text) = colours
                .iter()
                .find(|(colour, _)| colour == name)
                .unwrap_or_else(|| panic!("palette.toml: [{table}] has no {name}"));
            let [red, green, blue, alpha] = colour(table, name, text);
            let percent: u32 = percent
                .parse()
                .ok()
                .filter(|p| *p <= 100)
                .unwrap_or_else(|| {
                    panic!("palette.toml: [roles] {role} = {taken:?}: not a percentage")
                });
            let alpha = (u32::from(alpha) * percent + 50) / 100;
            [red, green, blue, alpha as u8]
        });
    }
    let high = get("high-contrast");
    if high.len() != roles.len() {
        panic!(
            "palette.toml: [high-contrast] has {} colours and [roles] has {}",
            high.len(),
            roles.len()
        );
    }
    write_variant(
        &mut code,
        "high-contrast",
        "HIGH_CONTRAST",
        &roles,
        |role| {
            let (_, text) = high
                .iter()
                .find(|(name, _)| name == role)
                .unwrap_or_else(|| panic!("palette.toml: [high-contrast] has no {role}"));
            colour("high-contrast", role, text)
        },
    );

    for (table, constant) in [
        ("groups-light", "GROUPS_LIGHT"),
        ("groups-dark", "GROUPS_DARK"),
    ] {
        let groups = get(table);
        writeln!(
            code,
            "\n/// The tab-group colours of [{table}]: the name's colour and the band's."
        )
        .unwrap();
        writeln!(
            code,
            "pub const {constant}: [(&str, [Rgba; 2]); {}] = [",
            groups.len()
        )
        .unwrap();
        for (name, list) in groups {
            let colours: Vec<[u8; 4]> = list
                .trim_matches(|c| c == '[' || c == ']')
                .split(',')
                .map(|part| colour(table, name, part.trim().trim_matches('"')))
                .collect();
            let [strong, band] = colours[..] else {
                panic!("palette.toml: [{table}] {name} is not two colours");
            };
            writeln!(code, "    ({name:?}, [{strong:?}, {band:?}]),").unwrap();
        }
        code.push_str("];\n");
    }

    code.push_str(
        "\n/// The colour of the system that each role takes while a contrast theme is on, and how many\n\
         /// percent of it is opaque. `palette.toml`, [system-colours].\n",
    );
    writeln!(
        code,
        "pub const SYSTEM: [Option<(SystemColour, u8)>; ROLE_COUNT] = ["
    )
    .unwrap();
    let system = get("system-colours");
    for role in &roles {
        // A role with no line keeps its colour of `[high-contrast]` under a contrast theme.
        // The check refuses such a file, so this only matters while the file is being edited.
        let Some((_, text)) = system.iter().find(|(name, _)| name == *role) else {
            writeln!(code, "    None, // {role}").unwrap();
            continue;
        };
        let (name, percent) = text.split_once('@').unwrap_or((text, "100"));
        if !SYSTEM_NAMES.contains(&name) {
            panic!(
                "palette.toml: [system-colours] {role} = {text:?}: {name} is not one of {SYSTEM_NAMES:?}"
            );
        }
        let percent: u32 = percent
            .parse()
            .ok()
            .filter(|percent| *percent <= 100)
            .unwrap_or_else(|| {
                panic!("palette.toml: [system-colours] {role} = {text:?}: not a percentage")
            });
        writeln!(
            code,
            "    Some((SystemColour::{name}, {})), // {role}",
            (percent * 255 + 50) / 100
        )
        .unwrap();
    }
    code.push_str("];\n");
    code
}
