// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Check 32, the font service (issue #400, F5 of `docs/design/process-broker.md`).
//!
//! Each test says what a content process that holds one page may send to the font service, for
//! every message of its channel; some go through the real gate (a thread of the first process, a
//! channel of the process's own, a stand-in for the service). What the service itself refuses (a
//! system font that it never named) is tested against the real service, in
//! `components/fonts/tests/system_font_service.rs`.
//!
//! The identifier of a system font is made differently on each system, so these tests run where
//! it holds a path (Linux).

#![cfg(target_os = "linux")]

use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use app_units::Au;
use embedder_traits::EventLoopWaker;
use fonts_traits::{
    FontDataAndIndex, FontIdentifier, LocalFontIdentifier, ProcessFontRequest,
    SystemFontServiceMessage, SystemFontServiceProxySender,
};
use paint_api::PaintMessage;
use preck_broker::fonts::{check, rule};
use preck_broker::{
    MOST_FONT_INSTANCES, MOST_FONT_KEYS, MOST_FONT_VARIATIONS, ProcessRecord, admit_font_service,
    admit_paint, paint,
};
use profile_traits::mem::{ProcessReports, ReportsChan};
use servo_base::generic_channel::{GenericSender, GenericSharedMemory, channel};
use servo_base::id::{PainterId, PipelineId, PipelineNamespace, PipelineNamespaceId, WebViewId};
// The list of public suffixes is read through the resource reader, as in the engine.
use servo_default_resources as _;
use servo_url::ServoUrl;
use style::values::computed::font::{GenericFontFamily, SingleFontFamily};
use stylo_atoms::Atom;
use webrender_api::{
    FontInstanceKey, FontInstanceOptions, FontInstancePlatformOptions, FontKey, FontVariation,
    IdNamespace,
};

struct NoWaker;

impl EventLoopWaker for NoWaker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(NoWaker)
    }

    fn wake(&self) {}
}

fn own() -> ServoUrl {
    ServoUrl::parse("http://www.own.example/page.html").expect("an address")
}

/// One content process that holds one page, whose window's painter is `own_painter`; and the
/// painter of the window of another process.
struct World {
    record: Arc<ProcessRecord>,
    own_painter: PainterId,
    foreign_painter: PainterId,
}

fn world() -> World {
    // The namespace of ids is one for each thread, and each test runs on a thread of its own: the
    // thread is the content process's, and makes the numbers of its own.
    PipelineNamespace::install(PipelineNamespaceId(9));
    let record = ProcessRecord::quiet("test");
    let own_painter = PainterId::from(IdNamespace(3));
    let webview = WebViewId::new(own_painter);
    record.hold_url(&own());
    record.hold_pipeline(
        PipelineId {
            namespace_id: PipelineNamespaceId(1),
            index: servo_base::id::Index::new(1).expect("an index"),
        },
        webview,
        &own(),
    );
    World {
        record,
        own_painter,
        foreign_painter: PainterId::from(IdNamespace(4)),
    }
}

fn local_identifier(path: &str) -> LocalFontIdentifier {
    LocalFontIdentifier {
        path: Atom::from(path),
        face_index: 0,
        named_instance_index: 0,
    }
}

fn local(path: &str) -> FontIdentifier {
    FontIdentifier::Local(local_identifier(path))
}

fn instance(
    painter: PainterId,
    identifier: FontIdentifier,
    size: Au,
    variations: Vec<FontVariation>,
) -> (
    SystemFontServiceMessage,
    servo_base::generic_channel::GenericReceiver<FontInstanceKey>,
) {
    let (reply, answers) = channel().expect("a channel");
    (
        SystemFontServiceMessage::GetFontInstance(
            painter,
            identifier,
            size,
            FontInstanceOptions::default(),
            FontInstancePlatformOptions::default(),
            variations,
            reply,
        ),
        answers,
    )
}

fn variations(count: usize) -> Vec<FontVariation> {
    (0..count)
        .map(|index| FontVariation {
            tag: index as u32,
            value: 1.0,
        })
        .collect()
}

/// The name of a message, for the log of the stand-in.
fn name_of(message: &SystemFontServiceMessage) -> &'static str {
    match message {
        SystemFontServiceMessage::GetFontTemplates(..) => "GetFontTemplates",
        SystemFontServiceMessage::GetFontInstance(..) => "GetFontInstance",
        SystemFontServiceMessage::GetFontData(..) => "GetFontData",
        SystemFontServiceMessage::PrefetchFontKeys(_) => "PrefetchFontKeys",
        SystemFontServiceMessage::GetFontKey(..) => "GetFontKey",
        SystemFontServiceMessage::GetFontInstanceKey(..) => "GetFontInstanceKey",
        SystemFontServiceMessage::CollectMemoryReport(_) => "CollectMemoryReport",
        SystemFontServiceMessage::Exit(_) => "Exit",
        SystemFontServiceMessage::Ping => "Ping",
        SystemFontServiceMessage::ForProcess(_, request) => name_of_request(request),
        SystemFontServiceMessage::ProcessEnded(_) => "ProcessEnded",
    }
}

/// The name of what a gate sends on for its process.
fn name_of_request(request: &ProcessFontRequest) -> &'static str {
    match request {
        ProcessFontRequest::GetFontTemplates(..) => "GetFontTemplates",
        ProcessFontRequest::GetFontInstance(..) => "GetFontInstance",
        ProcessFontRequest::GetFontData(..) => "GetFontData",
    }
}

#[test]
fn check_32_what_only_the_first_process_sends_to_the_font_service_is_refused() {
    // `fonts::check`, every message of the channel.
    let world = world();
    let record = &world.record;
    let painter = world.own_painter;

    let (exit, _) = channel::<()>().expect("a channel");
    assert!(
        check(record, &SystemFontServiceMessage::Exit(exit)).is_err(),
        "Exit stops the service for every process"
    );
    let (reports, _) = channel::<ProcessReports>().expect("a channel");
    assert!(
        check(
            record,
            &SystemFontServiceMessage::CollectMemoryReport(ReportsChan(reports))
        )
        .is_err()
    );

    // What a content process sends all the time.
    let (templates, _) = channel().expect("a channel");
    assert!(
        check(
            record,
            &SystemFontServiceMessage::GetFontTemplates(
                None,
                SingleFontFamily::Generic(GenericFontFamily::Serif),
                templates
            )
        )
        .is_ok()
    );
    let (data, _) = channel::<Option<FontDataAndIndex>>().expect("a channel");
    assert!(
        check(
            record,
            &SystemFontServiceMessage::GetFontData(
                local_identifier("/usr/share/fonts/a.ttf"),
                data
            )
        )
        .is_ok()
    );
    assert!(check(record, &SystemFontServiceMessage::Ping).is_ok());
    assert!(check(record, &SystemFontServiceMessage::PrefetchFontKeys(painter)).is_ok());
    let (key, _) = channel().expect("a channel");
    assert!(check(record, &SystemFontServiceMessage::GetFontKey(painter, key)).is_ok());
    let (key, _) = channel().expect("a channel");
    assert!(
        check(
            record,
            &SystemFontServiceMessage::GetFontInstanceKey(painter, key)
        )
        .is_ok()
    );
    assert!(
        check(
            record,
            &instance(
                painter,
                local("/usr/share/fonts/a.ttf"),
                Au::from_px(16),
                vec![]
            )
            .0
        )
        .is_ok()
    );
}

#[test]
fn check_32_keys_and_instances_are_those_of_a_window_the_process_holds_a_page_of() {
    let world = world();
    let record = &world.record;
    let foreign = world.foreign_painter;

    assert!(check(record, &SystemFontServiceMessage::PrefetchFontKeys(foreign)).is_err());
    let (key, _) = channel().expect("a channel");
    assert!(check(record, &SystemFontServiceMessage::GetFontKey(foreign, key)).is_err());
    let (key, _) = channel().expect("a channel");
    assert!(
        check(
            record,
            &SystemFontServiceMessage::GetFontInstanceKey(foreign, key)
        )
        .is_err()
    );
    assert!(
        check(
            record,
            &instance(
                foreign,
                local("/usr/share/fonts/a.ttf"),
                Au::from_px(16),
                vec![]
            )
            .0
        )
        .is_err(),
        "the service keeps a list of free keys for every painter that a process names"
    );
}

#[test]
fn check_32_a_font_that_is_not_a_system_font_has_no_instance_and_the_variations_are_few() {
    let world = world();
    let record = &world.record;
    let painter = world.own_painter;
    let size = Au::from_px(16);

    // The service panics its thread at the identifier of a web font.
    for identifier in [
        FontIdentifier::Web(
            ServoUrl::parse("http://www.own.example/font.woff2").expect("an address"),
        ),
        FontIdentifier::ArrayBuffer(uuid::Uuid::nil()),
    ] {
        assert!(
            check(record, &instance(painter, identifier, size, vec![]).0).is_err(),
            "an identifier that is not a system font's"
        );
    }

    let font = local("/usr/share/fonts/a.ttf");
    assert!(
        check(
            record,
            &instance(
                painter,
                font.clone(),
                size,
                variations(MOST_FONT_VARIATIONS)
            )
            .0
        )
        .is_ok()
    );
    assert!(
        check(
            record,
            &instance(painter, font, size, variations(MOST_FONT_VARIATIONS + 1)).0
        )
        .is_err()
    );
}

/// The font service, a stand-in: it writes down the name of each message that reaches it, and
/// answers the ones that wait for an answer with keys of the namespace 77.
fn stand_in_service() -> (
    GenericSender<SystemFontServiceMessage>,
    Arc<Mutex<Vec<&'static str>>>,
) {
    let (service, port) = channel::<SystemFontServiceMessage>().expect("a channel");
    let log = Arc::new(Mutex::new(Vec::new()));
    let written = Arc::clone(&log);
    thread::spawn(move || {
        while let Ok(message) = port.recv() {
            written
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(name_of(&message));
            match message {
                SystemFontServiceMessage::ForProcess(_, request) => match request {
                    ProcessFontRequest::GetFontInstance(.., reply) => {
                        let _ = reply.send(FontInstanceKey::new(IdNamespace(77), 2));
                    },
                    ProcessFontRequest::GetFontData(_, reply) => {
                        let _ = reply.send(None);
                    },
                    ProcessFontRequest::GetFontTemplates(.., reply) => {
                        let _ = reply.send(Vec::new());
                    },
                },
                SystemFontServiceMessage::GetFontKey(_, reply) => {
                    let _ = reply.send(FontKey::new(IdNamespace(77), 1));
                },
                SystemFontServiceMessage::GetFontInstanceKey(_, reply) |
                SystemFontServiceMessage::GetFontInstance(.., reply) => {
                    let _ = reply.send(FontInstanceKey::new(IdNamespace(77), 2));
                },
                SystemFontServiceMessage::GetFontData(_, reply) => {
                    let _ = reply.send(None);
                },
                SystemFontServiceMessage::GetFontTemplates(.., reply) => {
                    let _ = reply.send(Vec::new());
                },
                SystemFontServiceMessage::Exit(reply) => {
                    let _ = reply.send(());
                },
                SystemFontServiceMessage::PrefetchFontKeys(_) |
                SystemFontServiceMessage::CollectMemoryReport(_) |
                SystemFontServiceMessage::Ping |
                SystemFontServiceMessage::ProcessEnded(_) => {},
            }
        }
    });
    (service, log)
}

fn answered<T: for<'de> serde::Deserialize<'de> + serde::Serialize>(
    answers: &servo_base::generic_channel::GenericReceiver<T>,
) -> Option<T> {
    answers.try_recv_timeout(Duration::from_secs(5)).ok()
}

#[test]
fn check_32_through_the_gate_only_what_is_allowed_reaches_the_service_and_a_refusal_is_answered() {
    let world = world();
    let (service, log) = stand_in_service();
    let gated = admit_font_service(&world.record, &SystemFontServiceProxySender(service));
    let gated = gated.0;

    // What is allowed goes to the service, and is answered by it.
    let (reply, answers) = channel::<FontKey>().expect("a channel");
    gated
        .send(SystemFontServiceMessage::GetFontKey(
            world.own_painter,
            reply,
        ))
        .expect("the gate takes it");
    assert_eq!(answered(&answers), Some(FontKey::new(IdNamespace(77), 1)));

    // What is not goes nowhere, and what waits gets the key that `Paint` gives for a painter that
    // it does not know: a key of that painter's namespace that no font has.
    let (reply, answers) = channel::<FontKey>().expect("a channel");
    gated
        .send(SystemFontServiceMessage::GetFontKey(
            world.foreign_painter,
            reply,
        ))
        .expect("the gate takes it");
    assert_eq!(
        answered(&answers),
        Some(FontKey::new(world.foreign_painter.into(), u32::MAX)),
        "a refused key is answered with a dummy"
    );
    let (reply, answers) = channel::<FontInstanceKey>().expect("a channel");
    gated
        .send(SystemFontServiceMessage::GetFontInstanceKey(
            world.foreign_painter,
            reply,
        ))
        .expect("the gate takes it");
    assert_eq!(
        answered(&answers),
        Some(FontInstanceKey::new(world.foreign_painter.into(), u32::MAX))
    );
    let (message, answers) = instance(
        world.foreign_painter,
        local("/etc/passwd"),
        Au::from_px(16),
        vec![],
    );
    gated.send(message).expect("the gate takes it");
    assert_eq!(
        answered(&answers),
        Some(FontInstanceKey::new(world.foreign_painter.into(), u32::MAX)),
        "a refused instance is answered with a dummy"
    );
    let (exit, exited) = channel::<()>().expect("a channel");
    gated
        .send(SystemFontServiceMessage::Exit(exit))
        .expect("the gate takes it");
    assert!(
        answered(&exited).is_none(),
        "Exit is dropped, and its sender with it"
    );
    let (reports, _reported) = channel::<ProcessReports>().expect("a channel");
    gated
        .send(SystemFontServiceMessage::CollectMemoryReport(ReportsChan(
            reports,
        )))
        .expect("the gate takes it");

    // A message after the refusals is passed on: the gate goes on, and the log is what reached
    // the service.
    let (reply, answers) = channel::<FontKey>().expect("a channel");
    gated
        .send(SystemFontServiceMessage::GetFontKey(
            world.own_painter,
            reply,
        ))
        .expect("the gate takes it");
    assert!(answered(&answers).is_some());
    assert_eq!(
        *log.lock().unwrap_or_else(PoisonError::into_inner),
        ["GetFontKey", "GetFontKey"]
    );
    assert_eq!(world.record.refused(), 5);
}

#[test]
fn check_32_a_process_is_given_a_bounded_number_of_keys_and_instances_and_the_others_are_not_affected()
 {
    let world = world();
    let other = world_with_the_same_window(&world);
    let painter = world.own_painter;

    // Keys: the process is given `MOST_FONT_KEYS`, and then dummies.
    let (reply, answers) = channel::<FontKey>().expect("a channel");
    for _ in 0..MOST_FONT_KEYS {
        let passed = rule(
            &world.record,
            SystemFontServiceMessage::GetFontKey(painter, reply.clone()),
        );
        assert!(passed.is_some(), "a key within the bound");
    }
    assert!(
        rule(
            &world.record,
            SystemFontServiceMessage::GetFontKey(painter, reply.clone())
        )
        .is_none(),
        "the key after the last"
    );
    assert_eq!(
        answered(&answers),
        Some(FontKey::new(painter.into(), u32::MAX)),
        "a dummy"
    );
    assert_eq!(world.record.refused(), 1);
    // The bound is each process's own.
    assert!(rule(&other, SystemFontServiceMessage::GetFontKey(painter, reply)).is_some());
    let (again, _answers) = channel::<FontKey>().expect("a channel");
    never_ends::never_ends(&world.record, || {
        let message = SystemFontServiceMessage::GetFontKey(painter, again.clone());
        assert!(rule(&world.record, message).is_none());
    });

    // Instance keys have a bound of their own.
    let (reply, answers) = channel::<FontInstanceKey>().expect("a channel");
    for _ in 0..MOST_FONT_KEYS {
        assert!(
            rule(
                &world.record,
                SystemFontServiceMessage::GetFontInstanceKey(painter, reply.clone())
            )
            .is_some()
        );
    }
    assert!(
        rule(
            &world.record,
            SystemFontServiceMessage::GetFontInstanceKey(painter, reply)
        )
        .is_none()
    );
    assert_eq!(
        answered(&answers),
        Some(FontInstanceKey::new(painter.into(), u32::MAX))
    );

    // Instances: the same instance asked for again is not counted, and `MOST_FONT_INSTANCES`
    // different ones are let through.
    let font = local("/usr/share/fonts/a.ttf");
    let asks = |record: &Arc<ProcessRecord>, size: Au| {
        let (message, answers) = instance(painter, font.clone(), size, vec![]);
        (rule(record, message).is_some(), answers)
    };
    for _ in 0..1000 {
        assert!(
            asks(&world.record, Au::from_px(16)).0,
            "the same instance again"
        );
    }
    for index in 0..(MOST_FONT_INSTANCES as i32 - 1) {
        assert!(
            asks(&world.record, Au(index + 100_000)).0,
            "instance {index} within the bound"
        );
    }
    let (passed, answers) = asks(&world.record, Au(-1));
    assert!(!passed, "one different instance too many");
    assert_eq!(
        answered(&answers),
        Some(FontInstanceKey::new(painter.into(), u32::MAX))
    );
    assert!(
        asks(&world.record, Au::from_px(16)).0,
        "an instance that it asked for before is still its own"
    );
    assert!(asks(&other, Au(-1)).0, "another process's bound is its own");
    never_ends::never_ends(&world.record, || assert!(!asks(&world.record, Au(-1)).0));
    let (keys, _answers) = channel::<FontInstanceKey>().expect("a channel");
    never_ends::never_ends(&world.record, || {
        let message = SystemFontServiceMessage::GetFontInstanceKey(painter, keys.clone());
        assert!(rule(&world.record, message).is_none());
    });
}

#[path = "support/never_ends.rs"]
mod never_ends;

/// A second process that holds a page in the same window.
fn world_with_the_same_window(world: &World) -> Arc<ProcessRecord> {
    let record = ProcessRecord::quiet("other");
    record.hold_url(&own());
    record.hold_pipeline(
        PipelineId {
            namespace_id: PipelineNamespaceId(2),
            index: servo_base::id::Index::new(1).expect("an index"),
        },
        WebViewId::new(world.own_painter),
        &own(),
    );
    record
}

#[test]
fn check_32_a_key_that_the_service_gives_through_the_gate_is_the_processs_to_add() {
    // `fonts::note_given_key` and `paint::check` (#1028): the keys of a web font, through the
    // font gate as a page asks for them.
    let world = world();
    let painter = world.own_painter;
    let (service, port) = channel::<SystemFontServiceMessage>().expect("a channel");
    thread::spawn(move || {
        let mut number = 0;
        while let Ok(message) = port.recv() {
            number += 1;
            match message {
                SystemFontServiceMessage::ForProcess(
                    _,
                    ProcessFontRequest::GetFontInstance(painter, .., reply),
                ) => {
                    let _ = reply.send(FontInstanceKey::new(painter.into(), number));
                },
                SystemFontServiceMessage::GetFontKey(painter, reply) => {
                    let _ = reply.send(FontKey::new(painter.into(), number));
                },
                SystemFontServiceMessage::GetFontInstanceKey(painter, reply) |
                SystemFontServiceMessage::GetFontInstance(painter, .., reply) => {
                    let _ = reply.send(FontInstanceKey::new(painter.into(), number));
                },
                _ => {},
            }
        }
    });
    let gated = admit_font_service(&world.record, &SystemFontServiceProxySender(service)).0;
    let other = world_with_the_same_window(&world);
    let add_font = |font| {
        PaintMessage::AddFont(
            painter,
            font,
            Arc::new(GenericSharedMemory::from_bytes(b"a font")),
            0,
        )
    };
    let add_instance = |instance, font| {
        PaintMessage::AddFontInstance(
            painter,
            instance,
            font,
            16.0,
            FontInstanceOptions::default(),
            FontInstancePlatformOptions::default(),
            Vec::new(),
        )
    };
    let passes = |record: &Arc<ProcessRecord>, message| paint::rule(record, message).is_some();

    let (reply, answers) = channel::<FontKey>().expect("a channel");
    gated
        .send(SystemFontServiceMessage::GetFontKey(painter, reply))
        .expect("the gate takes it");
    let font = answered(&answers).expect("a key");
    let (reply, answers) = channel::<FontInstanceKey>().expect("a channel");
    gated
        .send(SystemFontServiceMessage::GetFontInstanceKey(painter, reply))
        .expect("the gate takes it");
    let web_instance = answered(&answers).expect("a key");

    // They are the process's that asked, and no other's.
    assert!(!passes(&other, add_font(font)));
    assert!(passes(&world.record, add_font(font)));
    assert!(passes(&world.record, add_instance(web_instance, font)));
    assert!(!passes(&other, add_instance(web_instance, font)));
    assert_eq!(world.record.refused(), 0);

    // The instance of a system font is the service's own: the process is given no right to it.
    let (message, answers) = instance(
        painter,
        local("/usr/share/fonts/a.ttf"),
        Au(960),
        Vec::new(),
    );
    gated.send(message).expect("the gate takes it");
    let system = answered(&answers).expect("a key");
    assert!(!passes(&world.record, add_instance(system, font)));

    // What the record holds goes with the process: nothing keeps it once its senders are gone.
    let record = Arc::downgrade(&world.record);
    drop(gated);
    drop(world);
    let began = std::time::Instant::now();
    while record.strong_count() > 0 {
        assert!(
            began.elapsed() < Duration::from_secs(10),
            "the record stays"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

/// Each font gate has a number of its own, which the service answers by (#1357): a process
/// cannot write it, and the service is told when the process's channel has closed.
#[test]
fn check_32_what_the_service_answers_by_the_process_is_sent_on_with_the_number_of_its_gate() {
    let world = world();
    let painter = world.own_painter;
    let (service, port) = channel::<SystemFontServiceMessage>().expect("a channel");
    let target = SystemFontServiceProxySender(service);
    let first = admit_font_service(&world.record, &target).0;
    let second = admit_font_service(&world_with_the_same_window(&world), &target).0;

    // The number that the gate put around the next message.
    let next = || match port.try_recv_timeout(Duration::from_secs(10)) {
        Ok(SystemFontServiceMessage::ForProcess(process, request)) => {
            // The stand-in answers an instance, which the gate waits for.
            let name = name_of_request(&request);
            if let ProcessFontRequest::GetFontInstance(.., reply) = request {
                let _ = reply.send(FontInstanceKey::new(painter.into(), 1));
            }
            (process, name)
        },
        _ => panic!("not a message of a process"),
    };
    let ask = |gate: &GenericSender<SystemFontServiceMessage>| {
        let (templates, _) = channel().expect("a channel");
        let (data, _) = channel::<Option<FontDataAndIndex>>().expect("a channel");
        let (message, _) = instance(
            painter,
            local("/usr/share/fonts/a.ttf"),
            Au(960),
            Vec::new(),
        );
        let messages = [
            SystemFontServiceMessage::GetFontTemplates(
                None,
                SingleFontFamily::Generic(GenericFontFamily::Serif),
                templates,
            ),
            SystemFontServiceMessage::GetFontData(local_identifier("/usr/share/fonts/a.ttf"), data),
            message,
        ];
        let mut numbers = Vec::new();
        for message in messages {
            let name = name_of(&message);
            gate.send(message).expect("the gate takes it");
            let (process, passed) = next();
            assert_eq!(passed, name);
            numbers.push(process);
        }
        assert!(numbers[0] != 0 && numbers.iter().all(|&number| number == numbers[0]));
        numbers[0]
    };
    let (one, two) = (ask(&first), ask(&second));
    assert_ne!(one, two);

    // A process may not say which process it is.
    let (templates, answers) = channel().expect("a channel");
    first
        .send(SystemFontServiceMessage::ForProcess(
            two,
            ProcessFontRequest::GetFontTemplates(
                None,
                SingleFontFamily::Generic(GenericFontFamily::Serif),
                templates,
            ),
        ))
        .expect("the gate takes it");
    first
        .send(SystemFontServiceMessage::ProcessEnded(two))
        .expect("the gate takes it");
    assert!(answers.try_recv_timeout(Duration::from_secs(10)).is_err());

    drop(first);
    match port.try_recv_timeout(Duration::from_secs(10)) {
        Ok(SystemFontServiceMessage::ProcessEnded(ended)) => assert_eq!(ended, one),
        _ => panic!("not the end of the first process"),
    }
}

/// What the process was given and did not delete is named to painting when its last gate has
/// gone, so that painting's record of the window does not keep it (#1501). Not before: the font
/// gate may still be noting a key.
#[test]
fn check_32_the_keys_of_a_process_that_has_ended_are_named_to_painting() {
    let world = world();
    let (service, _log) = stand_in_service();
    let fonts = admit_font_service(&world.record, &SystemFontServiceProxySender(service)).0;
    let (painting, painted) = crossbeam_channel::unbounded();
    let api = admit_paint(&world.record, painting, Box::new(NoWaker));

    let (reply, answers) = channel::<FontKey>().expect("a channel");
    fonts
        .send(SystemFontServiceMessage::GetFontKey(
            world.own_painter,
            reply,
        ))
        .expect("the gate takes it");
    let key = answered(&answers).expect("a key");
    let (reply, answers) = channel::<FontInstanceKey>().expect("a channel");
    fonts
        .send(SystemFontServiceMessage::GetFontInstanceKey(
            world.own_painter,
            reply,
        ))
        .expect("the gate takes it");
    let instance = answered(&answers).expect("a key");

    drop(api);
    assert!(
        painted.recv_timeout(Duration::from_millis(500)).is_err(),
        "the font gate is still there"
    );
    drop(fonts);
    let Ok(Ok(PaintMessage::FontsOfEndedProcess(painter, pages, keys, instances))) =
        painted.recv_timeout(Duration::from_secs(10))
    else {
        panic!("painting is not told of the end of the process");
    };
    assert_eq!(painter, PainterId::from(key.0));
    assert_eq!(pages.len(), 1);
    assert_eq!((keys, instances), (vec![key], vec![instance]));
}
