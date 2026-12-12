/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// The test fonts are made into local font identifiers from their paths, which is different on
// each platform (see `local_identifier` and `identifier_path` below); everything else here is the
// same on all of them.
mod font_context {
    use std::collections::HashMap;
    use std::ffi::OsStr;
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicI32, Ordering};
    use std::thread;

    use app_units::Au;
    use fonts::{
        FallbackFontSelectionOptions, FontContext, FontData, FontDataAndIndex, FontDescriptor,
        FontFamilyDescriptor, FontIdentifier, FontSearchScope, FontTemplate,
        FontTemplateDescriptor, FontTemplates, LocalFontIdentifier, SkrifaFont,
        SystemFontServiceMessage, SystemFontServiceProxy, SystemFontServiceProxySender,
        fallback_font_families,
    };
    use icu_locale_core::subtags::Language;
    use net_traits::ResourceThreads;
    use paint_api::CrossProcessPaintApi;
    use parking_lot::Mutex;
    use servo_arc::Arc as ServoArc;
    use servo_base::generic_channel::{self, GenericReceiver};
    use skrifa::font::Blob;
    use style::ArcSlice;
    use style::computed_values::font_optical_sizing::T as FontOpticalSizing;
    use style::properties::longhands::font_variant_caps::computed_value::T as FontVariantCaps;
    use style::properties::style_structs::Font as FontStyleStruct;
    use style::values::computed::font::{
        FamilyName, FontFamily, FontFamilyList, FontFamilyNameSyntax, FontStyle, FontSynthesis,
        FontWeight, FontWidth, SingleFontFamily,
    };
    use stylo_atoms::Atom;
    use webrender_api::{FontInstanceKey, FontKey, IdNamespace};

    struct TestContext {
        context: FontContext,
        system_font_service: Arc<MockSystemFontService>,
        system_font_service_proxy: Arc<SystemFontServiceProxy>,
    }

    impl TestContext {
        fn new() -> TestContext {
            let (system_font_service, system_font_service_proxy) = MockSystemFontService::spawn();
            let (core_sender, _) = generic_channel::channel().unwrap();
            let mock_resource_threads = ResourceThreads::new(core_sender);
            let mock_paint_api = CrossProcessPaintApi::dummy();

            Self {
                context: FontContext::new(
                    system_font_service_proxy.clone(),
                    mock_paint_api,
                    mock_resource_threads,
                ),
                system_font_service,
                system_font_service_proxy,
            }
        }
    }

    impl Drop for TestContext {
        fn drop(&mut self) {
            self.system_font_service_proxy.exit();
        }
    }

    /// The identifier of a local font that the test makes from the path of a file. The test
    /// fonts are not installed, so there is no system identifier for them. Linux and the other
    /// platforms of Fontconfig name a font by its path and index, macOS by its PostScript name
    /// and path, and Windows by a descriptor (family, weight, stretch and style), which has
    /// no path: the descriptor of a test font takes the path for its family name, so that
    /// each test font has an identifier of its own and `identifier_path` can give it back.
    #[cfg(any(target_os = "linux", target_os = "android", target_os = "freebsd"))]
    fn local_identifier(path: &std::path::Path) -> LocalFontIdentifier {
        LocalFontIdentifier {
            path: path.to_str().expect("Could not load test font").into(),
            face_index: 0,
            named_instance_index: 0,
        }
    }

    #[cfg(target_os = "macos")]
    fn local_identifier(path: &std::path::Path) -> LocalFontIdentifier {
        LocalFontIdentifier {
            postscript_name: path
                .file_stem()
                .and_then(OsStr::to_str)
                .expect("Could not load test font")
                .into(),
            path: path.to_str().expect("Could not load test font").into(),
        }
    }

    #[cfg(target_os = "windows")]
    fn local_identifier(path: &std::path::Path) -> LocalFontIdentifier {
        LocalFontIdentifier {
            font_descriptor: Arc::new(dwrote::FontDescriptor {
                family_name: path.to_str().expect("Could not load test font").to_owned(),
                weight: dwrote::FontWeight::Regular,
                stretch: dwrote::FontStretch::Normal,
                style: dwrote::FontStyle::Normal,
            }),
        }
    }

    /// The path that [`local_identifier`] was made from.
    #[cfg(any(
        target_os = "linux",
        target_os = "android",
        target_os = "freebsd",
        target_os = "macos"
    ))]
    fn identifier_path(identifier: &LocalFontIdentifier) -> PathBuf {
        PathBuf::from(&*identifier.path)
    }

    #[cfg(target_os = "windows")]
    fn identifier_path(identifier: &LocalFontIdentifier) -> PathBuf {
        PathBuf::from(&identifier.font_descriptor.family_name)
    }

    fn font_face_name(identifier: &FontIdentifier) -> String {
        let FontIdentifier::Local(local_identifier) = identifier else {
            unreachable!("Should never create a web font for this test.");
        };
        identifier_path(local_identifier)
            .file_name()
            .and_then(OsStr::to_str)
            .map(|string| string.replace(".ttf", ""))
            .expect("Could not extract font face name.")
    }

    struct MockSystemFontService {
        families: Mutex<HashMap<String, FontTemplates>>,
        find_font_count: AtomicI32,
        /// How many times the bytes of a font were asked for.
        font_data_count: AtomicI32,
    }

    /// The directory a test font's path names, if the font has been "moved": the path of a
    /// font in `MOVED_DIRECTORY` does not exist, and the mock service, which is the only one
    /// that may read files, serves the bytes of the font of that name from `tests/support`.
    const MOVED_DIRECTORY: &str = "/nonexistent-preck-test-fonts";

    fn support_path(name: &str) -> PathBuf {
        let mut path: PathBuf = [env!("CARGO_MANIFEST_DIR"), "tests", "support", "CSSTest"]
            .iter()
            .collect();
        path.push(name);
        path
    }

    impl MockSystemFontService {
        fn spawn() -> (Arc<MockSystemFontService>, Arc<SystemFontServiceProxy>) {
            let (sender, receiver) = generic_channel::channel().unwrap();
            let system_font_service = Arc::new(Self::new());

            let system_font_service_clone = system_font_service.clone();
            thread::Builder::new()
                .name("MockSystemFontService".to_owned())
                .spawn(move || system_font_service_clone.run(receiver))
                .expect("Thread spawning failed");
            (
                system_font_service,
                SystemFontServiceProxy::new(&SystemFontServiceProxySender(sender)),
            )
        }

        fn run(&self, receiver: GenericReceiver<SystemFontServiceMessage>) {
            loop {
                match receiver.recv().unwrap() {
                    SystemFontServiceMessage::GetFontTemplates(
                        descriptor_to_match,
                        font_family,
                        result_sender,
                    ) => {
                        self.find_font_count.fetch_add(1, Ordering::Relaxed);

                        let SingleFontFamily::FamilyName(family_name) = font_family else {
                            let _ = result_sender.send(vec![]);
                            continue;
                        };

                        let _ = result_sender.send(
                            self.families
                                .lock()
                                .get_mut(&*family_name.name)
                                .map(|family| {
                                    family.find_for_descriptor(descriptor_to_match.as_ref())
                                })
                                .unwrap()
                                .into_iter()
                                .map(|template| template.borrow().clone())
                                .collect(),
                        );
                    },
                    SystemFontServiceMessage::GetFontInstanceKey(_, result_sender) |
                    SystemFontServiceMessage::GetFontInstance(_, _, _, _, _, _, result_sender) => {
                        let _ = result_sender.send(FontInstanceKey(IdNamespace(0), 0));
                    },
                    SystemFontServiceMessage::GetFontData(identifier, result_sender) => {
                        self.font_data_count.fetch_add(1, Ordering::Relaxed);
                        let path = identifier_path(&identifier);
                        let path = match path.strip_prefix(MOVED_DIRECTORY) {
                            Ok(name) => support_path(name.to_str().unwrap()),
                            Err(_) => path,
                        };
                        let data = std::fs::read(path).ok().map(|bytes| FontDataAndIndex {
                            data: FontData::from_vec(bytes),
                            index: identifier.index(),
                        });
                        let _ = result_sender.send(data);
                    },
                    SystemFontServiceMessage::GetFontKey(_, result_sender) => {
                        let _ = result_sender.send(FontKey(IdNamespace(0), 0));
                    },
                    SystemFontServiceMessage::Exit(result_sender) => {
                        let _ = result_sender.send(());
                        break;
                    },
                    SystemFontServiceMessage::PrefetchFontKeys(_) => {},
                    SystemFontServiceMessage::Ping => {},
                    SystemFontServiceMessage::CollectMemoryReport(..) => {},
                }
            }
        }

        fn new() -> Self {
            let proxy = Self {
                families: Default::default(),
                find_font_count: AtomicI32::new(0),
                font_data_count: AtomicI32::new(0),
            };

            let mut csstest_ascii = FontTemplates::default();
            proxy.add_face(&mut csstest_ascii, "csstest-ascii");

            let mut csstest_moved = FontTemplates::default();
            proxy.add_face_at(
                &mut csstest_moved,
                PathBuf::from(MOVED_DIRECTORY).join("csstest-basic-regular.ttf"),
                &support_path("csstest-basic-regular.ttf"),
            );

            let mut csstest_basic = FontTemplates::default();
            proxy.add_face(&mut csstest_basic, "csstest-basic-regular");

            let mut fallback = FontTemplates::default();
            proxy.add_face(&mut fallback, "csstest-basic-regular");

            {
                let mut families = proxy.families.lock();
                families.insert("CSSTest ASCII".to_owned(), csstest_ascii);
                families.insert("CSSTest Moved".to_owned(), csstest_moved);
                families.insert("CSSTest Basic".to_owned(), csstest_basic);
                families.insert(
                    fallback_font_families(FallbackFontSelectionOptions::default())[0].to_owned(),
                    fallback,
                );
            }

            proxy
        }

        fn add_face(&self, family: &mut FontTemplates, name: &str) {
            let path = support_path(&format!("{name}.ttf"));
            self.add_face_at(family, path.clone(), &path);
        }

        /// Add a face that is named by `path` and described by the file at `file`.
        fn add_face_at(&self, family: &mut FontTemplates, path: PathBuf, file: &PathBuf) {
            let local_font_identifier = local_identifier(&path);

            let bytes = std::fs::read(file).unwrap();
            let skrifa_font = SkrifaFont::new(Blob::Shared(Arc::new(bytes)), 0).unwrap();
            let descriptor = FontTemplateDescriptor::from_skrifa_font(&skrifa_font);

            family.add_template(FontTemplate::new(
                FontIdentifier::Local(local_font_identifier),
                descriptor,
                None,
            ));
        }
    }

    fn style() -> FontStyleStruct {
        let mut style = FontStyleStruct::initial_values();
        style.compute_font_hash();
        style
    }

    fn font_family(names: Vec<&str>) -> FontFamily {
        let names = names.into_iter().map(|name| {
            SingleFontFamily::FamilyName(FamilyName {
                name: Atom::from(name),
                syntax: FontFamilyNameSyntax::Quoted,
            })
        });

        FontFamily {
            families: FontFamilyList {
                list: ArcSlice::from_iter(names),
            },
            is_system_font: false,
            is_initial: false,
        }
    }

    #[test]
    fn test_font_group_is_cached_by_style() {
        let context = TestContext::new();

        let style1 = style();

        let mut style2 = style();
        style2.set_font_style(FontStyle::ITALIC);

        assert!(
            std::ptr::eq(
                &*context.context.font_group(ServoArc::new(style1.clone())),
                &*context.context.font_group(ServoArc::new(style1.clone())),
            ),
            "the same font group should be returned for two styles with the same hash"
        );

        assert!(
            !std::ptr::eq(
                &*context.context.font_group(ServoArc::new(style1.clone())),
                &*context.context.font_group(ServoArc::new(style2.clone())),
            ),
            "different font groups should be returned for two styles with different hashes"
        )
    }

    #[test]
    fn test_font_group_find_by_codepoint() {
        let mut context = TestContext::new();

        let mut style = style();
        style.set_font_family(font_family(vec!["CSSTest ASCII", "CSSTest Basic"]));

        let group = context.context.font_group(ServoArc::new(style));

        let font = group
            .find_by_codepoint(&mut context.context, 'a', None, Language::UNKNOWN)
            .unwrap();
        assert_eq!(&font_face_name(&font.identifier()), "csstest-ascii");
        assert_eq!(
            context
                .system_font_service
                .find_font_count
                .fetch_add(0, Ordering::Relaxed),
            1,
            "only the first font in the list should have been loaded"
        );

        let font = group
            .find_by_codepoint(&mut context.context, 'a', None, Language::UNKNOWN)
            .unwrap();
        assert_eq!(&font_face_name(&font.identifier()), "csstest-ascii");
        assert_eq!(
            context
                .system_font_service
                .find_font_count
                .fetch_add(0, Ordering::Relaxed),
            1,
            "we shouldn't load the same font a second time"
        );

        let font = group
            .find_by_codepoint(&mut context.context, 'á', None, Language::UNKNOWN)
            .unwrap();
        assert_eq!(&font_face_name(&font.identifier()), "csstest-basic-regular");
        assert_eq!(
            context
                .system_font_service
                .find_font_count
                .fetch_add(0, Ordering::Relaxed),
            2,
            "both fonts should now have been loaded"
        );
    }

    #[test]
    fn test_font_fallback() {
        let mut context = TestContext::new();

        let mut style = style();
        style.set_font_family(font_family(vec!["CSSTest ASCII"]));

        let group = context.context.font_group(ServoArc::new(style));

        let font = group
            .find_by_codepoint(&mut context.context, 'a', None, Language::UNKNOWN)
            .unwrap();
        assert_eq!(
            &font_face_name(&font.identifier()),
            "csstest-ascii",
            "a family in the group should be used if there is a matching glyph"
        );

        let font = group
            .find_by_codepoint(&mut context.context, 'á', None, Language::UNKNOWN)
            .unwrap();
        assert_eq!(
            &font_face_name(&font.identifier()),
            "csstest-basic-regular",
            "a fallback font should be used if there is no matching glyph in the group"
        );
    }

    #[test]
    fn test_font_template_is_cached() {
        let context = TestContext::new();

        let mut font_descriptor = FontDescriptor {
            weight: FontWeight::normal(),
            width: FontWidth::hundred(),
            style: FontStyle::normal(),
            variant: FontVariantCaps::Normal,
            pt_size: Au(10),
            variation_settings: vec![],
            synthesis_weight: FontSynthesis::Auto,
            optical_sizing: FontOpticalSizing::Auto,
        };

        let family = SingleFontFamily::FamilyName(FamilyName {
            name: "CSSTest Basic".into(),
            syntax: FontFamilyNameSyntax::Quoted,
        });
        let family_descriptor = FontFamilyDescriptor::new(family, FontSearchScope::Any);

        let font_template = context
            .context
            .matching_templates(&font_descriptor, &family_descriptor)[0]
            .clone();

        let _ = context
            .context
            .matching_templates(&font_descriptor, &family_descriptor);

        assert_eq!(
            context
                .system_font_service
                .find_font_count
                .fetch_add(0, Ordering::Relaxed),
            1,
            "we should only have requested matching templates from the font service once"
        );

        let font1 = context
            .context
            .font(font_template.clone(), &font_descriptor)
            .unwrap();

        font_descriptor.pt_size = Au(20);
        let font2 = context
            .context
            .font(font_template.clone(), &font_descriptor)
            .unwrap();

        assert_ne!(
            font1.descriptor.pt_size, font2.descriptor.pt_size,
            "the same font should not have been returned"
        );

        assert_eq!(
            context
                .system_font_service
                .find_font_count
                .fetch_add(0, Ordering::Relaxed),
            1,
            "we should only have fetched the template data from the cache thread once"
        );
    }

    /// A process that may not open files makes its system fonts from the bytes that the
    /// system font service sends. The font here is named by a path that does not exist, so
    /// opening the file would fail, and the font service is asked for the bytes once.
    #[test]
    fn test_system_font_is_made_from_the_bytes_the_service_sends() {
        let context = TestContext::new();

        let mut font_descriptor = FontDescriptor {
            weight: FontWeight::normal(),
            width: FontWidth::hundred(),
            style: FontStyle::normal(),
            variant: FontVariantCaps::Normal,
            pt_size: Au(10),
            variation_settings: vec![],
            synthesis_weight: FontSynthesis::Auto,
            optical_sizing: FontOpticalSizing::Auto,
        };

        let family = SingleFontFamily::FamilyName(FamilyName {
            name: "CSSTest Moved".into(),
            syntax: FontFamilyNameSyntax::Quoted,
        });
        let family_descriptor = FontFamilyDescriptor::new(family, FontSearchScope::Any);
        let font_template = context
            .context
            .matching_templates(&font_descriptor, &family_descriptor)[0]
            .clone();

        let FontIdentifier::Local(local_identifier) = font_template.borrow().identifier().clone()
        else {
            unreachable!("The test font is a system font.");
        };
        assert!(
            !identifier_path(&local_identifier).exists(),
            "the file of the test font must not exist, or the test shows nothing"
        );

        let font1 = context
            .context
            .font(font_template.clone(), &font_descriptor)
            .expect("the font should be made from the bytes the service sent");
        assert!(font1.glyph_index('a').is_some());

        font_descriptor.pt_size = Au(20);
        let font2 = context
            .context
            .font(font_template.clone(), &font_descriptor)
            .expect("a second size of the font should be made too");
        assert_ne!(font1.descriptor.pt_size, font2.descriptor.pt_size);

        let expected = std::fs::read(support_path("csstest-basic-regular.ttf")).unwrap();
        let data_and_index = font1
            .font_data_and_index()
            .expect("the font should already have its bytes, and not open the file");
        let actual: &[u8] = data_and_index.data.as_ref();
        assert_eq!(actual, expected.as_slice());
        assert_eq!(data_and_index.index, 0);

        assert_eq!(
            context
                .system_font_service
                .font_data_count
                .fetch_add(0, Ordering::Relaxed),
            1,
            "the bytes of a font should be asked for once, not once for each size"
        );
    }
}
