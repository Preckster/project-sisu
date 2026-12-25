// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A font that the system font service has listed and whose file is then taken away, as when a
//! font is uninstalled while the browser runs (issue #1183). The real service lists two test
//! fonts, which a Fontconfig file of the test's own names, and a real `FontContext` uses them.
//! The file can also go after it was last looked at and before WebRender opens it (issue #1272):
//! WebRender's real glyph rasterizer is then given what `Paint` was given.
//!
//! Fontconfig reads its file once in a process, and whether there is one process or several is
//! also decided once. So each case runs this test program again, with the Fontconfig file and
//! the number of processes in the environment.

#![cfg(target_os = "linux")]

mod font_file_gone {
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::sync::{Arc, Mutex, PoisonError};
    use std::thread;

    use fonts::{FontContext, FontIdentifier, FontRef, SystemFontService, SystemFontServiceProxy};
    use icu_locale_core::subtags::Language;
    use net_traits::ResourceThreads;
    use paint_api::{CrossProcessPaintApi, PaintMessage};
    use profile_traits::mem::{ProfilerChan, ProfilerMsg};
    use servo_arc::Arc as ServoArc;
    use servo_base::generic_channel::{self, GenericCallback};
    use servo_base::id::PainterId;
    use servo_config::opts::{self, Opts};
    use style::ArcSlice;
    use style::computed_values::font_optical_sizing::T as FontOpticalSizing;
    use style::properties::longhands::font_variant_caps::computed_value::T as FontVariantCaps;
    use style::properties::style_structs::Font as FontStyleStruct;
    use style::values::computed::font::{
        FamilyName, FontFamily, FontFamilyList, FontFamilyNameSyntax, FontStyle, FontSynthesis,
        FontSynthesisStyle, FontWeight, FontWidth, SingleFontFamily,
    };
    use stylo_atoms::Atom;
    use webrender_api::{
        FontInstanceFlags, FontInstanceKey, FontKey, FontTemplate, IdNamespace, NativeFontHandle,
    };
    use wr_glyph_rasterizer::GlyphRasterizer;

    const CASE: &str = "PRECK_TEST_FONT_FILE_GONE";
    const GONE: &str = "csstest-ascii.ttf";
    const NEXT: &str = "csstest-basic-regular.ttf";

    /// How `Paint` was asked to load a font.
    #[derive(Debug, PartialEq)]
    enum Loaded {
        FromFile(PathBuf),
        FromBytes(Vec<u8>),
    }

    #[derive(Default)]
    struct Warnings(Mutex<Vec<String>>);

    impl log::Log for Warnings {
        fn enabled(&self, metadata: &log::Metadata) -> bool {
            metadata.level() <= log::Level::Warn
        }

        fn log(&self, record: &log::Record) {
            if self.enabled(record.metadata()) {
                self.0
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(record.args().to_string());
            }
        }

        fn flush(&self) {}
    }

    struct Case {
        context: FontContext,
        proxy: Arc<SystemFontServiceProxy>,
        loaded: Arc<Mutex<Vec<Loaded>>>,
        warnings: &'static Warnings,
        fonts: PathBuf,
    }

    impl Drop for Case {
        fn drop(&mut self) {
            self.proxy.exit();
        }
    }

    impl Case {
        fn start(fonts: PathBuf, several_processes: bool) -> Case {
            opts::initialize_options(Opts {
                force_ipc: several_processes,
                ..Default::default()
            });
            assert_eq!(generic_channel::use_ipc(), several_processes);
            let warnings: &'static Warnings = Box::leak(Box::default());
            log::set_logger(warnings).expect("no other logger");
            log::set_max_level(log::LevelFilter::Warn);

            let loaded = Arc::new(Mutex::new(Vec::new()));
            let log = Arc::clone(&loaded);
            let mut next_key = 0;
            // `Paint`, a stand-in: it gives keys, and writes down the fonts that it is asked
            // to load.
            let callback = GenericCallback::new(move |message| {
                let load = |font| {
                    log.lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push(font)
                };
                match message.expect("a message") {
                    PaintMessage::GenerateFontKeys(keys, instance_keys, reply, painter) => {
                        let keys = (0..keys)
                            .map(|_| {
                                next_key += 1;
                                FontKey::new(painter.into(), next_key)
                            })
                            .collect();
                        let instance_keys = (0..instance_keys)
                            .map(|_| {
                                next_key += 1;
                                FontInstanceKey::new(painter.into(), next_key)
                            })
                            .collect();
                        let _ = reply.send((keys, instance_keys));
                    },
                    PaintMessage::AddSystemFont(_, _, handle) => {
                        load(Loaded::FromFile(handle.path))
                    },
                    PaintMessage::AddFont(_, _, data, _) => load(Loaded::FromBytes(data.to_vec())),
                    _ => {},
                }
            })
            .expect("a callback");
            let paint = CrossProcessPaintApi::new(callback);
            let (profiler, port) = generic_channel::channel::<ProfilerMsg>().expect("a channel");
            thread::spawn(move || while port.recv().is_ok() {});
            let proxy = SystemFontServiceProxy::new(&SystemFontService::spawn(
                paint.clone(),
                ProfilerChan(profiler),
            ));
            let (core, _) = generic_channel::channel().expect("a channel");
            let context = FontContext::new(proxy.clone(), paint, ResourceThreads::new(core));
            Case {
                context,
                proxy,
                loaded,
                warnings,
                fonts,
            }
        }

        /// Have the service list the family, without reading the font's file.
        fn list(&self, family: &str) {
            let templates = self.proxy.find_matching_font_templates(
                None,
                &SingleFontFamily::FamilyName(family_name(family)),
            );
            assert_eq!(templates.len(), 1, "{family} is listed");
        }

        /// The font that draws "a" where the style names the two test families.
        fn font_for_a(&self) -> FontRef {
            let mut style = FontStyleStruct::initial_values();
            style.set_font_family(FontFamily {
                families: FontFamilyList {
                    list: ArcSlice::from_iter(
                        ["CSSTest ASCII", "CSSTest Basic"]
                            .into_iter()
                            .map(|name| SingleFontFamily::FamilyName(family_name(name))),
                    ),
                },
                is_system_font: false,
                is_initial: false,
            });
            style.set_font_style(FontStyle::normal());
            style.set_font_weight(FontWeight::normal());
            style.set_font_width(FontWidth::hundred());
            style.set_font_variant_caps(FontVariantCaps::Normal);
            style.set_font_optical_sizing(FontOpticalSizing::Auto);
            style.set_font_synthesis_weight(FontSynthesis::Auto);
            style.set_font_synthesis_style(FontSynthesisStyle::Auto);
            self.context
                .font_group(ServoArc::new(style))
                .find_by_codepoint(&self.context, 'a', None, Language::UNKNOWN)
                .expect("a font")
        }

        fn take_away(&self, name: &str) {
            std::fs::remove_file(self.fonts.join(name)).expect("the file is taken away");
        }

        fn warned(&self, text: &str) -> bool {
            self.warnings
                .0
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .iter()
                .any(|warning| warning.contains(text))
        }

        fn loaded(&self, font: &FontRef) -> Vec<Loaded> {
            font.key(
                PainterId::from(IdNamespace(3)),
                &self.context,
                FontInstanceFlags::empty(),
            );
            // `Paint` is told on another path than the one that answers for the key.
            for _ in 0..1000 {
                if !self.loaded.lock().expect("no panic").is_empty() {
                    break;
                }
                thread::sleep(std::time::Duration::from_millis(10));
            }
            std::mem::take(&mut *self.loaded.lock().expect("no panic"))
        }
    }

    fn family_name(name: &str) -> FamilyName {
        FamilyName {
            name: Atom::from(name),
            syntax: FontFamilyNameSyntax::Identifiers,
        }
    }

    fn file_of(font: &FontRef) -> String {
        let FontIdentifier::Local(ref identifier) = *font.identifier() else {
            panic!("a system font");
        };
        Path::new(&*identifier.path)
            .file_name()
            .expect("a file name")
            .to_string_lossy()
            .into_owned()
    }

    /// The file is gone when the text is laid out: the next font draws it.
    fn gone_before_its_bytes_are_read(case: &Case) {
        case.list("CSSTest ASCII");
        case.take_away(GONE);
        let font = case.font_for_a();
        assert_eq!(file_of(&font), NEXT);
        assert!(case.warned("is passed over"), "a line in the log");
        assert_eq!(
            case.loaded(&font),
            [Loaded::FromFile(case.fonts.join(NEXT))]
        );
    }

    /// The file is gone when `Paint` is to load the font, which has been read: `Paint` is given
    /// the bytes.
    fn gone_after_its_bytes_are_read(case: &Case) {
        let bytes = std::fs::read(case.fonts.join(GONE)).expect("the test font");
        let font = case.font_for_a();
        assert_eq!(file_of(&font), GONE);
        case.take_away(GONE);
        assert_eq!(case.loaded(&font), [Loaded::FromBytes(bytes)]);
    }

    /// The file is gone when WebRender opens it, after the handle for it has been made: the
    /// font has no glyphs, a line is logged, and the process goes on.
    fn gone_after_the_handle_is_made(case: &Case) {
        let font = case.font_for_a();
        assert_eq!(file_of(&font), GONE);
        let loaded = case.loaded(&font);
        let [Loaded::FromFile(path)] = &loaded[..] else {
            panic!("Paint is given the file");
        };
        case.take_away(GONE);

        let workers = rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .expect("a thread");
        let mut rasterizer = GlyphRasterizer::new(Arc::new(workers), None, true);
        let key = FontKey::new(IdNamespace(3), 1);
        rasterizer.add_font(
            key,
            FontTemplate::Native(NativeFontHandle {
                path: path.clone(),
                index: 0,
            }),
        );
        assert_eq!(rasterizer.get_glyph_index(key, 'a'), None);
        assert!(case.warned("cannot be opened"), "a line in the log");
    }

    /// Run `test` of this program again, on fonts of its own.
    fn run(test: &str, case: fn(&Case)) {
        if let Ok(several) = std::env::var(CASE) {
            let fonts = PathBuf::from(std::env::var_os("PRECK_TEST_FONTS").expect("the fonts"));
            case(&Case::start(fonts, several == "several"));
            println!("the case ran");
            return;
        }
        for processes in ["one", "several"] {
            let directory = std::env::temp_dir().join(format!(
                "preck-font-gone-{}-{test}-{processes}",
                std::process::id()
            ));
            let fonts = directory.join("fonts");
            std::fs::create_dir_all(&fonts).expect("a directory");
            for name in [GONE, NEXT] {
                let support = Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("tests/support/CSSTest")
                    .join(name);
                std::fs::copy(support, fonts.join(name)).expect("a copy of a test font");
            }
            let configuration = directory.join("fonts.conf");
            std::fs::write(
                &configuration,
                format!(
                    "<?xml version=\"1.0\"?>\n<fontconfig><dir>{}</dir><cachedir>{}</cachedir></fontconfig>\n",
                    fonts.display(),
                    directory.join("cache").display()
                ),
            )
            .expect("a Fontconfig file");
            let output = Command::new(std::env::current_exe().expect("this program"))
                .args([&format!("font_file_gone::{test}"), "--exact", "--nocapture"])
                .env(CASE, processes)
                .env("PRECK_TEST_FONTS", &fonts)
                .env("FONTCONFIG_FILE", &configuration)
                .output()
                .expect("this program runs again");
            let _ = std::fs::remove_dir_all(&directory);
            let said = String::from_utf8_lossy(&output.stdout);
            assert!(
                output.status.success() && said.contains("the case ran"),
                "with {processes} process(es): {said}\n{}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }

    #[test]
    fn a_listed_font_whose_file_is_gone_is_passed_over() {
        run(
            "a_listed_font_whose_file_is_gone_is_passed_over",
            gone_before_its_bytes_are_read,
        );
    }

    #[test]
    fn a_font_whose_file_goes_before_webrender_opens_it_has_no_glyphs() {
        run(
            "a_font_whose_file_goes_before_webrender_opens_it_has_no_glyphs",
            gone_after_the_handle_is_made,
        );
    }

    #[test]
    fn a_font_that_was_read_is_loaded_from_its_bytes_when_its_file_is_gone() {
        run(
            "a_font_that_was_read_is_loaded_from_its_bytes_when_its_file_is_gone",
            gone_after_its_bytes_are_read,
        );
    }
}
