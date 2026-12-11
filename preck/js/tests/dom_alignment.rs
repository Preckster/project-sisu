// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A struct with an alignment above 16 does not compile as a DOM object (issue 8 of
//! `docs/design/boa-swap/milestone-2.md`).
//!
//! `js::dom::Dom::new` refuses it with a compile-time assertion. A refusal at compile time can
//! only be seen by compiling something, so this test runs `rustc` on two small programs against
//! the `js` crate as it was built for this test: one with a struct of alignment 16, which has to
//! compile, and one each of alignment 32 and 64, which must not, with the message of the
//! assertion in the compiler's output. Run with `--nocapture` to see that output.
//!
//! Where the built crates are is asked of Cargo, through the JSON messages of `cargo build`.
//! The test does not look into the target directory itself: how that directory is arranged is
//! Cargo's own business, and it differs between versions of Cargo. `cargo test` has built the
//! library with the same profile and features just before, so that call compiles nothing.
//!
//! Boa only: there is no `js::dom` under the feature `spidermonkey`.

#![cfg(all(feature = "boa", target_pointer_width = "64"))]

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::str::Chars;
use std::sync::OnceLock;

/// The text of the assertion in `Dom::new` (`preck/js/src/boa/dom/handle.rs`).
const MESSAGE: &str = "js::dom: the alignment of a DOM object must be 16 or less, or it cannot be found again from a reference to its parent";

fn program(align: usize) -> String {
    format!(
        r"
use boa_engine::gc::{{Finalize, Trace, Tracer}};
use js::dom::{{Dom, DomStruct}};

#[repr(C, align({align}))]
struct Aligned(u8);

impl Finalize for Aligned {{}}

// SAFETY: a number holds no handle of the collector.
unsafe impl Trace for Aligned {{
    unsafe fn trace(&self, _tracer: &mut Tracer) {{}}
    unsafe fn trace_non_roots(&self) {{}}
    fn run_finalizer(&self) {{}}
}}

// SAFETY: for alignment 16 this holds; above it, it does not, and `Dom::new` has to say so.
unsafe impl DomStruct for Aligned {{}}

fn main() {{
    let object = Dom::new(Aligned(1));
    assert_eq!(object.0, 1);
}}
"
    )
}

/// What `rustc` has to be told to compile a program against `js`.
#[derive(Debug, PartialEq)]
struct Built {
    /// The library of `preck-js`, which is named `js`.
    js: PathBuf,
    /// The library of `boa_engine`, for the names of the collector that the program uses.
    boa_engine: PathBuf,
    /// The directories of every other crate of the build, each one once.
    dependencies: Vec<PathBuf>,
}

/// Reads a JSON string whose opening quotation mark has been read already, up to and including
/// the closing one.
fn json_string(chars: &mut Chars<'_>) -> String {
    let mut string = String::new();
    loop {
        match chars.next().expect("the end of a JSON string") {
            '"' => return string,
            '\\' => match chars.next().expect("the character after a backslash") {
                'b' => string.push('\u{8}'),
                'f' => string.push('\u{c}'),
                'n' => string.push('\n'),
                'r' => string.push('\r'),
                't' => string.push('\t'),
                'u' => {
                    let digits: String = chars.by_ref().take(4).collect();
                    let character = u32::from_str_radix(&digits, 16)
                        .ok()
                        .and_then(char::from_u32)
                        .expect("four hexadecimal digits of one character after \\u");
                    string.push(character);
                },
                // A quotation mark, a backslash or a slash.
                character => string.push(character),
            },
            character => string.push(character),
        }
    }
}

/// The value of `"filenames"` in one of Cargo's JSON messages; empty if the message has none.
fn filenames(message: &str) -> Vec<PathBuf> {
    const KEY: &str = "\"filenames\":[";
    let Some(start) = message.find(KEY) else {
        return Vec::new();
    };
    let mut chars = message[start + KEY.len()..].chars();
    let mut names = Vec::new();
    loop {
        match chars.next() {
            Some('"') => names.push(PathBuf::from(json_string(&mut chars))),
            Some(',') => {},
            Some(']') => return names,
            other => panic!("{other:?} between the file names of the message {message}"),
        }
    }
}

fn rlib_among(names: Vec<PathBuf>) -> Option<PathBuf> {
    names.into_iter().find(|name| {
        name.extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("rlib"))
    })
}

/// Reads the output of `cargo build --message-format=json`: one message on each line, and one of
/// the kind `compiler-artifact` for each crate that the build needed, with the files made for it.
fn built_from(messages: &str) -> Built {
    let mut js = None;
    let mut boa_engine = None;
    let mut dependencies = Vec::new();
    for message in messages
        .lines()
        .filter(|message| message.contains("\"reason\":\"compiler-artifact\""))
    {
        let names = filenames(message);
        // The library of this package is named `js`; the package says which `js` is meant.
        if message.contains("#preck-js@") && message.contains("\"name\":\"js\"") {
            js = rlib_among(names);
        } else if message.contains("\"name\":\"boa_engine\"") {
            boa_engine = rlib_among(names);
        } else {
            for name in &names {
                let directory = name
                    .parent()
                    .expect("the directory of a file")
                    .to_path_buf();
                if !dependencies.contains(&directory) {
                    dependencies.push(directory);
                }
            }
        }
    }
    Built {
        js: js.unwrap_or_else(|| panic!("no rlib of js in the messages of Cargo:\n{messages}")),
        boa_engine: boa_engine.unwrap_or_else(|| {
            panic!("no rlib of boa_engine in the messages of Cargo:\n{messages}")
        }),
        dependencies,
    }
}

/// Has Cargo build `js` and say where it and the crates it depends on are; once for all tests.
///
/// The profile is `test` and the features are those of this test, so that it is the build that
/// `cargo test` made before it started this test: Cargo finds everything built and compiles
/// nothing.
fn built() -> &'static Built {
    static BUILT: OnceLock<Built> = OnceLock::new();
    BUILT.get_or_init(|| {
        let features = if cfg!(feature = "dom-live-count") {
            "boa,dom-live-count"
        } else {
            "boa"
        };
        let output = Command::new(env!("CARGO"))
            .args(["build", "--locked", "--profile", "test"])
            .args(["--package", "preck-js", "--lib", "--message-format=json"])
            .args(["--no-default-features", "--features", features])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .expect("cargo runs");
        assert!(
            output.status.success(),
            "cargo could not build preck-js:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        built_from(&String::from_utf8_lossy(&output.stdout))
    })
}

fn compile(name: &str, align: usize) -> Output {
    let built = built();

    let directory =
        std::env::temp_dir().join(format!("preck_js_dom_{name}_{}", std::process::id()));
    fs::create_dir_all(&directory).expect("a temporary directory");
    let source = directory.join("main.rs");
    fs::write(&source, program(align)).expect("the source file");

    // `--emit=obj` generates code, which is when the compile-time assertion of a generic
    // function is evaluated; `--emit=metadata` would not.
    let mut rustc = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()));
    rustc
        .arg("--edition=2024")
        .arg("--crate-type=bin")
        .arg("--emit=obj")
        .arg("--out-dir")
        .arg(&directory)
        .arg("--extern")
        .arg(format!("js={}", built.js.display()))
        .arg("--extern")
        .arg(format!("boa_engine={}", built.boa_engine.display()));
    for dependency in &built.dependencies {
        rustc
            .arg("-L")
            .arg(format!("dependency={}", dependency.display()));
    }
    let output = rustc.arg(&source).output().expect("rustc runs");

    fs::remove_dir_all(&directory).ok();
    output
}

#[test]
fn a_struct_of_alignment_16_compiles_as_a_dom_object() {
    let output = compile("ok", 16);
    assert!(
        output.status.success(),
        "alignment 16 must compile:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn a_struct_of_alignment_above_16_does_not_compile_as_a_dom_object() {
    for align in [32, 64] {
        let output = compile(&format!("fail{align}"), align);
        let stderr = String::from_utf8_lossy(&output.stderr);
        // Shown with `-- --nocapture`.
        eprintln!("--- rustc output for alignment {align} ---\n{stderr}");
        assert!(
            !output.status.success(),
            "alignment {align} must not compile"
        );
        assert!(
            stderr.contains(MESSAGE),
            "the output does not have the message of the assertion:\n{stderr}"
        );
    }
}

/// The messages of a build as Cargo 1.99.1 prints them: every crate's files are in `deps`.
/// Shortened: fields that are not read are left out, and so are most of the crates.
const MESSAGES_ONE_DIRECTORY: &str = r#"{"reason":"compiler-artifact","package_id":"registry+https://github.com/rust-lang/crates.io-index#quote@1.0.47","target":{"kind":["custom-build"],"crate_types":["bin"],"name":"build-script-build"},"features":["default","proc-macro"],"filenames":["/tree/target/debug/build/quote-cb66644ea05edbd9/build-script-build"],"executable":null,"fresh":true}
{"reason":"build-script-executed","package_id":"registry+https://github.com/rust-lang/crates.io-index#quote@1.0.47","linked_libs":[],"linked_paths":[],"cfgs":[],"env":[],"out_dir":"/tree/target/debug/build/quote-16720ff8b16631c2/out"}
{"reason":"compiler-artifact","package_id":"git+https://github.com/Preckster/boa?rev=7c4285c#boa_macros@0.22.0","target":{"kind":["proc-macro"],"crate_types":["proc-macro"],"name":"boa_macros"},"features":[],"filenames":["/tree/target/debug/deps/libboa_macros-3b74e1967ba91cb2.so"],"executable":null,"fresh":true}
{"reason":"compiler-artifact","package_id":"git+https://github.com/Preckster/boa?rev=7c4285c#boa_string@0.22.0","target":{"kind":["lib"],"crate_types":["lib"],"name":"boa_string"},"features":[],"filenames":["/tree/target/debug/deps/libboa_string-fdc3f21e0bbade0f.rlib","/tree/target/debug/deps/libboa_string-fdc3f21e0bbade0f.rmeta"],"executable":null,"fresh":true}
{"reason":"compiler-artifact","package_id":"git+https://github.com/Preckster/boa?rev=7c4285c#boa_engine@0.22.0","target":{"kind":["lib"],"crate_types":["lib"],"name":"boa_engine"},"features":["annex-b"],"filenames":["/tree/target/debug/deps/libboa_engine-0a1b2c3d4e5f6071.rlib","/tree/target/debug/deps/libboa_engine-0a1b2c3d4e5f6071.rmeta"],"executable":null,"fresh":true}
{"reason":"compiler-message","package_id":"path+file:///tree/preck/js#preck-js@0.1.0","target":{"kind":["lib"],"crate_types":["lib"],"name":"js"},"message":{"rendered":"warning: \"filenames\":[\"/nowhere/libjs.rlib\"]","level":"warning"}}
{"reason":"compiler-artifact","package_id":"path+file:///tree/preck/js#preck-js@0.1.0","target":{"kind":["lib"],"crate_types":["lib"],"name":"js"},"features":["boa"],"filenames":["/tree/target/debug/libjs.rlib","/tree/target/debug/deps/libjs-9f8e7d6c5b4a3921.rmeta"],"executable":null,"fresh":true}
{"reason":"build-finished","success":true}
"#;

/// The same build as Cargo 1.100.1 prints it: every crate has a directory of its own.
const MESSAGES_MANY_DIRECTORIES: &str = r#"{"reason":"compiler-artifact","package_id":"registry+https://github.com/rust-lang/crates.io-index#quote@1.0.47","target":{"kind":["custom-build"],"crate_types":["bin"],"name":"build-script-build"},"features":["default","proc-macro"],"filenames":["/tree/target/debug/build/quote/a87265b5078f5dd7/out/build_script_build-a87265b5078f5dd7"],"executable":null,"fresh":true}
{"reason":"compiler-artifact","package_id":"git+https://github.com/Preckster/boa?rev=7c4285c#boa_macros@0.22.0","target":{"kind":["proc-macro"],"crate_types":["proc-macro"],"name":"boa_macros"},"features":[],"filenames":["/tree/target/debug/build/boa_macros/c00165fd3568fd40/out/libboa_macros-c00165fd3568fd40.so"],"executable":null,"fresh":true}
{"reason":"compiler-artifact","package_id":"git+https://github.com/Preckster/boa?rev=7c4285c#boa_string@0.22.0","target":{"kind":["lib"],"crate_types":["lib"],"name":"boa_string"},"features":[],"filenames":["/tree/target/debug/build/boa_string/2ee61707572f1ece/out/libboa_string-2ee61707572f1ece.rlib","/tree/target/debug/build/boa_string/2ee61707572f1ece/out/libboa_string-2ee61707572f1ece.rmeta"],"executable":null,"fresh":true}
{"reason":"compiler-artifact","package_id":"git+https://github.com/Preckster/boa?rev=7c4285c#boa_engine@0.22.0","target":{"kind":["lib"],"crate_types":["lib"],"name":"boa_engine"},"features":["annex-b"],"filenames":["/tree/target/debug/build/boa_engine/77aa88bb99cc00dd/out/libboa_engine-77aa88bb99cc00dd.rlib","/tree/target/debug/build/boa_engine/77aa88bb99cc00dd/out/libboa_engine-77aa88bb99cc00dd.rmeta"],"executable":null,"fresh":true}
{"reason":"compiler-artifact","package_id":"path+file:///tree/preck/js#preck-js@0.1.0","target":{"kind":["lib"],"crate_types":["lib"],"name":"js"},"features":["boa"],"filenames":["/tree/target/debug/libjs.rlib","/tree/target/debug/build/preck-js/1122334455667788/out/libjs-1122334455667788.rmeta"],"executable":null,"fresh":true}
{"reason":"build-finished","success":true}
"#;

#[test]
fn cargo_messages_with_one_directory_for_all_crates() {
    assert_eq!(
        built_from(MESSAGES_ONE_DIRECTORY),
        Built {
            js: "/tree/target/debug/libjs.rlib".into(),
            boa_engine: "/tree/target/debug/deps/libboa_engine-0a1b2c3d4e5f6071.rlib".into(),
            dependencies: vec![
                "/tree/target/debug/build/quote-cb66644ea05edbd9".into(),
                "/tree/target/debug/deps".into(),
            ],
        }
    );
}

#[test]
fn cargo_messages_with_a_directory_for_each_crate() {
    assert_eq!(
        built_from(MESSAGES_MANY_DIRECTORIES),
        Built {
            js: "/tree/target/debug/libjs.rlib".into(),
            boa_engine:
                "/tree/target/debug/build/boa_engine/77aa88bb99cc00dd/out/libboa_engine-77aa88bb99cc00dd.rlib"
                    .into(),
            dependencies: vec![
                "/tree/target/debug/build/quote/a87265b5078f5dd7/out".into(),
                "/tree/target/debug/build/boa_macros/c00165fd3568fd40/out".into(),
                "/tree/target/debug/build/boa_string/2ee61707572f1ece/out".into(),
            ],
        }
    );
}

#[test]
fn file_names_with_escaped_characters() {
    // A path of Windows, where every backslash is written twice, and one with a quotation mark,
    // a character given by its number and a character outside ASCII.
    let message = r#"{"reason":"compiler-artifact","filenames":["C:\\tree\\target\\debug\\libjs.rlib","/a \"b\"/caf\u00e9/日本/libx.rlib"],"executable":null}"#;
    assert_eq!(
        filenames(message),
        [
            PathBuf::from(r"C:\tree\target\debug\libjs.rlib"),
            PathBuf::from("/a \"b\"/café/日本/libx.rlib"),
        ]
    );
    assert_eq!(
        filenames(r#"{"reason":"build-finished","success":true}"#),
        Vec::<PathBuf>::new()
    );
}
