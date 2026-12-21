// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The real system font service and what it will do for a process that names a font by an
//! identifier that it was never given (issue #400, F5 of `docs/design/process-broker.md`, check 32).
//!
//! On Linux an identifier of a system font is the path of the font's file, and the service used to
//! read the file at any path that a message named, and to have WebRender load it. The service now
//! reads and loads only the fonts that it named itself, in an answer to `GetFontTemplates`. These
//! tests start the real service (`SystemFontService::spawn`) with a stand-in for `Paint`, and ask it.

#![cfg(target_os = "linux")]

mod system_font_service {
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex, PoisonError};
    use std::thread;
    use std::time::Duration;

    use app_units::Au;
    use fonts::{FontIdentifier, LocalFontIdentifier, SystemFontService, SystemFontServiceMessage};
    use paint_api::{CrossProcessPaintApi, PaintMessage};
    use profile_traits::mem::{ProfilerChan, ProfilerMsg};
    use servo_base::generic_channel::{self, GenericCallback, GenericSender};
    use servo_base::id::PainterId;
    use servo_url::ServoUrl;
    use style::values::computed::font::{GenericFontFamily, SingleFontFamily};
    use stylo_atoms::Atom;
    use webrender_api::{
        FontInstanceKey, FontInstanceOptions, FontInstancePlatformOptions, FontKey, IdNamespace,
    };

    /// The service, and the paths of the fonts that it asked `Paint` to load.
    struct Service {
        sender: GenericSender<SystemFontServiceMessage>,
        loaded: Arc<Mutex<Vec<PathBuf>>>,
    }

    fn painter() -> PainterId {
        PainterId::from(IdNamespace(3))
    }

    fn start() -> Service {
        let loaded = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&loaded);
        let mut next_key = 0;
        // `Paint`, a stand-in: it gives keys, and writes down the fonts that it is asked to load.
        let paint = CrossProcessPaintApi::new(
            GenericCallback::new(move |message| match message.expect("a message") {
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
                    log.lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push(handle.path);
                },
                _ => {},
            })
            .expect("a callback"),
        );
        // The memory profiler, a stand-in that reads what the service registers with it.
        let (profiler, port) = generic_channel::channel::<ProfilerMsg>().expect("a channel");
        thread::spawn(move || while port.recv().is_ok() {});
        let sender = SystemFontService::spawn(paint, ProfilerChan(profiler)).0;
        Service { sender, loaded }
    }

    fn fonts_of_the_support_directory() -> PathBuf {
        [
            env!("CARGO_MANIFEST_DIR"),
            "tests",
            "support",
            "CSSTest",
            "csstest-ascii.ttf",
        ]
        .iter()
        .collect()
    }

    fn identifier(path: &str) -> LocalFontIdentifier {
        LocalFontIdentifier {
            path: Atom::from(path),
            face_index: 0,
            named_instance_index: 0,
        }
    }

    impl Drop for Service {
        fn drop(&mut self) {
            let (reply, answers) = generic_channel::channel().expect("a channel");
            if self
                .sender
                .send(SystemFontServiceMessage::Exit(reply))
                .is_ok()
            {
                let _ = answers.try_recv_timeout(Duration::from_secs(10));
            }
        }
    }

    impl Service {
        fn data(&self, identifier: LocalFontIdentifier) -> Option<usize> {
            let (reply, answers) = generic_channel::channel().expect("a channel");
            self.sender
                .send(SystemFontServiceMessage::GetFontData(identifier, reply))
                .expect("the service takes it");
            let data = answers
                .try_recv_timeout(Duration::from_secs(10))
                .unwrap_or_else(|_| panic!("an answer: the service is alive"));
            data.map(|data| data.data.as_ref().len())
        }

        /// `None` if the service did not answer: it dropped the request, and the sender with it.
        fn instance(&self, identifier: FontIdentifier) -> Option<FontInstanceKey> {
            let (reply, answers) = generic_channel::channel().expect("a channel");
            self.sender
                .send(SystemFontServiceMessage::GetFontInstance(
                    painter(),
                    identifier,
                    Au::from_px(16),
                    FontInstanceOptions::default(),
                    FontInstancePlatformOptions::default(),
                    Vec::new(),
                    reply,
                ))
                .expect("the service takes it");
            answers.try_recv_timeout(Duration::from_secs(10)).ok()
        }

        /// A system font that the service lists, by asking it for the generic families.
        fn listed_font(&self) -> LocalFontIdentifier {
            for family in [
                GenericFontFamily::None,
                GenericFontFamily::Serif,
                GenericFontFamily::SansSerif,
                GenericFontFamily::Monospace,
            ] {
                let (reply, answers) = generic_channel::channel().expect("a channel");
                self.sender
                    .send(SystemFontServiceMessage::GetFontTemplates(
                        None,
                        SingleFontFamily::Generic(family),
                        reply,
                    ))
                    .expect("the service takes it");
                let templates = answers
                    .try_recv_timeout(Duration::from_secs(30))
                    .unwrap_or_else(|_| panic!("an answer"));
                for template in templates {
                    if let FontIdentifier::Local(identifier) = template.identifier {
                        return identifier;
                    }
                }
            }
            panic!("the system has no font that the service lists: this test needs one");
        }

        /// The service is alive: it answers for a key.
        fn is_alive(&self) {
            let (reply, answers) = generic_channel::channel().expect("a channel");
            self.sender
                .send(SystemFontServiceMessage::GetFontKey(painter(), reply))
                .expect("the service takes it");
            answers
                .try_recv_timeout(Duration::from_secs(10))
                .unwrap_or_else(|_| panic!("a key: the service is alive"));
        }
    }

    #[test]
    fn a_font_that_the_service_never_named_is_not_read_and_not_loaded() {
        let service = start();

        // A file that is there and is a font, and a file that is not a font at all: neither is
        // one that the service named, so neither is read.
        let a_font = fonts_of_the_support_directory();
        assert!(a_font.exists(), "the test font is in the repository");
        for path in [a_font.to_str().expect("a path"), "/etc/passwd"] {
            assert_eq!(
                service.data(identifier(path)),
                None,
                "{path} is not a font that the service named"
            );
            assert_eq!(
                service.instance(FontIdentifier::Local(identifier(path))),
                None,
                "{path} is not loaded"
            );
        }
        service.is_alive();
        assert_eq!(
            *service
                .loaded
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
            Vec::<PathBuf>::new(),
            "`Paint` was asked to load nothing"
        );
    }

    #[test]
    fn a_font_that_is_not_a_system_font_has_no_instance_and_does_not_end_the_service() {
        let service = start();
        for identifier in [
            FontIdentifier::Web(
                ServoUrl::parse("http://www.example.org/a.woff2").expect("an address"),
            ),
            FontIdentifier::ArrayBuffer(uuid::Uuid::nil()),
        ] {
            assert_eq!(service.instance(identifier), None);
        }
        // The service used to panic its thread here (`unreachable!`).
        service.is_alive();
    }

    #[test]
    fn a_font_that_the_service_named_is_read_and_loaded() {
        let service = start();
        let listed = service.listed_font();
        let path = PathBuf::from(&*listed.path);

        let size = service.data(listed.clone());
        assert!(
            size.is_some_and(|size| size > 0),
            "the bytes of {path:?}, a font that the service named"
        );
        assert!(
            service.instance(FontIdentifier::Local(listed)).is_some(),
            "an instance of {path:?}"
        );
        assert_eq!(
            *service
                .loaded
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
            [path],
            "`Paint` was asked to load it"
        );
        service.is_alive();
    }
}
