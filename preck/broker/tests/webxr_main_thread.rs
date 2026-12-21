// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Check 38 against the real registry of the first process's main thread, with the channels
//! between processes on (issue #400, F41 of `docs/design/process-broker.md`; round 1 of the second
//! review of slice 6).
//!
//! The stand-in of `webxr.rs` answers on a thread of its own, as a registry that never waits for
//! anything. The real one answers **on the main thread**, in `run_one_frame`, with a blocking send
//! into the callback that the process wrote; and it grants a session as a thread of its own that
//! lives until it is told to quit. These tests run `MainThreadRegistry` itself, on a thread that
//! stands for the main thread and runs a frame every few milliseconds (the window of the first
//! process), with a discovery of its own that grants inline sessions as `Paint`'s fallback does,
//! and counts the devices that are alive. A test binary of its own, because the options are set
//! once for a process (`multiprocess`, which makes the channels IPC channels). **Linux only**, as
//! the descriptor tests are: the gates read through the IPC router on Windows (F32), and the
//! reads that wait for a full socket were not tried there.
#![cfg(target_os = "linux")]

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Once};
use std::thread;
use std::time::{Duration, Instant};

use embedder_traits::EventLoopWaker;
use preck_broker::ProcessRecord;
use preck_broker::webxr::{MOST_SESSIONS, Prefs, admit_with};
use profile_traits::generic_callback::GenericCallback as ProfileCallback;
use profile_traits::time::ProfilerChan;
use servo_base::generic_channel::GenericCallback;
use servo_base::id::{PainterId, PipelineId, PipelineNamespace, PipelineNamespaceId, WebViewId};
use servo_config::opts::{self, Opts};
// The list of public suffixes is read through the resource reader, as in the engine.
use servo_default_resources as _;
use servo_url::ServoUrl;
use webrender_api::IdNamespace;
use webxr_api::{
    ContextId, DeviceAPI, DiscoveryAPI, EnvironmentBlendMode, Error, Event, Floor, Frame,
    InputSource, LayerGrandManager, LayerGrandManagerAPI, LayerId, LayerInit, LayerManager,
    LayerManagerFactory, MainThreadRegistry, Native, Quitter, Registry, Session, SessionBuilder,
    SessionInit, SessionMode, Viewports,
};

fn in_several_processes() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        opts::initialize_options(Opts {
            multiprocess: true,
            ..Opts::default()
        })
    });
}

/// The frames of the main thread are this far apart.
const FRAME: Duration = Duration::from_millis(5);

struct NoWaker;

impl EventLoopWaker for NoWaker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(NoWaker)
    }

    fn wake(&self) {}
}

struct NoLayers;

impl LayerGrandManagerAPI<()> for NoLayers {
    fn create_layer_manager(
        &self,
        _factory: LayerManagerFactory<()>,
    ) -> Result<LayerManager, Error> {
        Err(Error::CommunicationError)
    }

    fn clone_layer_grand_manager(&self) -> LayerGrandManager<()> {
        LayerGrandManager::new(NoLayers)
    }
}

/// An inline session: the device counts itself while it is alive.
struct Device {
    live: Arc<AtomicUsize>,
    granted: Vec<String>,
}

impl DeviceAPI for Device {
    fn create_layer(&mut self, _: ContextId, _: LayerInit) -> Result<LayerId, Error> {
        Err(Error::InlineSession)
    }

    fn destroy_layer(&mut self, _: ContextId, _: LayerId) {}

    fn floor_transform(&self) -> Option<euclid::RigidTransform3D<f32, Native, Floor>> {
        None
    }

    fn viewports(&self) -> Viewports {
        Viewports { viewports: vec![] }
    }

    fn begin_animation_frame(&mut self, _: &[(ContextId, LayerId)]) -> Option<Frame> {
        None
    }

    fn end_animation_frame(&mut self, _: &[(ContextId, LayerId)]) {}

    fn initial_inputs(&self) -> Vec<InputSource> {
        vec![]
    }

    fn set_event_dest(&mut self, _: ProfileCallback<Event>) {}

    fn quit(&mut self) {
        self.live.fetch_sub(1, Ordering::SeqCst);
    }

    fn set_quitter(&mut self, _: Quitter) {}

    fn update_clip_planes(&mut self, _: f32, _: f32) {}

    fn environment_blend_mode(&self) -> EnvironmentBlendMode {
        EnvironmentBlendMode::Opaque
    }

    fn granted_features(&self) -> &[String] {
        &self.granted
    }
}

struct Discovery {
    live: Arc<AtomicUsize>,
    /// How many devices were made, ever.
    made: Arc<AtomicUsize>,
    changed: Arc<AtomicBool>,
    /// While it is set, a request for a session waits before it makes the device.
    hold: Arc<AtomicBool>,
    /// A request for a session has got as far as the discovery.
    inside: Arc<AtomicBool>,
}

impl DiscoveryAPI<()> for Discovery {
    fn request_session(
        &mut self,
        mode: SessionMode,
        init: &SessionInit,
        xr: SessionBuilder<()>,
    ) -> Result<Session, Error> {
        if mode != SessionMode::Inline {
            return Err(Error::NoMatchingDevice);
        }
        self.inside.store(true, Ordering::SeqCst);
        while self.hold.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(5));
        }
        let granted = init.validate(mode, &[])?;
        let live = Arc::clone(&self.live);
        let made = Arc::clone(&self.made);
        xr.spawn(move |_| {
            live.fetch_add(1, Ordering::SeqCst);
            made.fetch_add(1, Ordering::SeqCst);
            Ok(Device { live, granted })
        })
    }

    fn supports_session(&self, mode: SessionMode) -> bool {
        mode == SessionMode::Inline
    }

    fn poll_device_changed(&mut self) -> bool {
        self.changed.swap(false, Ordering::SeqCst)
    }
}

/// The first process's main thread, as far as the registry goes.
struct Main {
    registry: Registry,
    /// How many frames it has run.
    frames: Arc<AtomicUsize>,
    /// How many devices are alive.
    live: Arc<AtomicUsize>,
    /// How many devices were made, ever.
    made: Arc<AtomicUsize>,
    /// Set it, and the next frame says that the device changed.
    changed: Arc<AtomicBool>,
    /// Set it, and a request for a session waits in the discovery until it is cleared.
    hold: Arc<AtomicBool>,
    /// A request for a session is in the discovery.
    inside: Arc<AtomicBool>,
}

impl Main {
    fn start() -> Main {
        in_several_processes();
        // The namespace of ids is one for each thread, and each test runs on a thread of its own.
        PipelineNamespace::install(PipelineNamespaceId(9));
        let frames = Arc::new(AtomicUsize::new(0));
        let live = Arc::new(AtomicUsize::new(0));
        let made = Arc::new(AtomicUsize::new(0));
        let changed = Arc::new(AtomicBool::new(false));
        let hold = Arc::new(AtomicBool::new(false));
        let inside = Arc::new(AtomicBool::new(false));
        let (give, take) = mpsc::channel();
        let discovery = Discovery {
            live: Arc::clone(&live),
            made: Arc::clone(&made),
            changed: Arc::clone(&changed),
            hold: Arc::clone(&hold),
            inside: Arc::clone(&inside),
        };
        let for_thread = Arc::clone(&frames);
        thread::spawn(move || {
            let mut registry =
                MainThreadRegistry::<()>::new(Box::new(NoWaker), LayerGrandManager::new(NoLayers))
                    .expect("a registry");
            registry.register(discovery);
            give.send(registry.registry()).expect("the test");
            loop {
                registry.run_one_frame();
                for_thread.fetch_add(1, Ordering::SeqCst);
                thread::sleep(FRAME);
            }
        });
        Main {
            registry: take.recv().expect("the registry"),
            frames,
            live,
            made,
            changed,
            hold,
            inside,
        }
    }

    fn frames(&self) -> usize {
        self.frames.load(Ordering::SeqCst)
    }

    fn live(&self) -> usize {
        self.live.load(Ordering::SeqCst)
    }

    /// The main thread goes on drawing: it makes at least 20 frames in the next second (it makes
    /// about 200 when nothing holds it).
    fn keeps_drawing(&self) {
        let before = self.frames();
        thread::sleep(Duration::from_secs(1));
        let made = self.frames() - before;
        assert!(
            made >= 20,
            "the main thread made {made} frames in a second, and was stopped"
        );
    }
}

fn own() -> ServoUrl {
    ServoUrl::parse("http://www.own.example/page.html").expect("an address")
}

struct Process {
    record: Arc<ProcessRecord>,
    registry: Registry,
    painter: PainterId,
    page: PipelineId,
}

fn process(main: &Main, namespace: u32) -> Process {
    let record = ProcessRecord::quiet(format!("test {namespace}"));
    let painter = PainterId::from(IdNamespace(namespace));
    record.hold_url(&own());
    let page = PipelineId {
        namespace_id: PipelineNamespaceId(namespace),
        index: servo_base::id::Index::new(1).expect("an index"),
    };
    record.hold_pipeline(page, WebViewId::new(painter), &own());
    let registry = admit_with(&record, &main.registry, Prefs::default);
    Process {
        record,
        registry,
        painter,
        page,
    }
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "waited for {what} for 20 seconds"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

/// Send into `callback` until a send waits: the receiving end is not read, and the socket is
/// full. Returns when no more has gone in for a third of a second.
fn fill<F: Fn() -> bool + Send + 'static>(send: F) {
    let sent = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&sent);
    thread::spawn(move || {
        while send() {
            counted.fetch_add(1, Ordering::SeqCst);
        }
    });
    let mut last = 0;
    loop {
        thread::sleep(Duration::from_millis(333));
        let now = sent.load(Ordering::SeqCst);
        if now > 0 && now == last {
            return;
        }
        last = now;
    }
}

fn ask_if_supported(process: &mut Process) -> Receiver<Result<(), Error>> {
    let (sender, receiver) = mpsc::channel();
    let callback = ProfileCallback::new(move |message: Result<Result<(), Error>, _>| {
        if let Ok(answer) = message {
            let _ = sender.send(answer);
        }
    })
    .expect("a callback");
    process
        .registry
        .supports_session(SessionMode::Inline, callback);
    receiver
}

fn inline_init(process: &Process) -> SessionInit {
    SessionInit {
        required_features: vec!["viewer".to_owned()],
        optional_features: Vec::new(),
        first_person_observer_view: false,
        painter_id: process.painter,
    }
}

fn ask_for_a_session(process: &mut Process) -> Receiver<Result<Session, Error>> {
    let (sender, receiver) = mpsc::channel();
    let callback = ProfileCallback::new(move |message: Result<Result<Session, Error>, _>| {
        if let Ok(answer) = message {
            let _ = sender.send(answer);
        }
    })
    .expect("a callback");
    let init = inline_init(process);
    process
        .registry
        .request_session(SessionMode::Inline, init, callback);
    receiver
}

fn answer<T>(receiver: &Receiver<T>) -> T {
    receiver
        .recv_timeout(Duration::from_secs(5))
        .expect("an answer within 5 seconds")
}

fn is_supported(receiver: &Receiver<Result<(), Error>>) -> bool {
    matches!(answer(receiver), Ok(()))
}

#[test]
fn check_38_a_reply_that_the_process_never_reads_does_not_stop_the_main_thread() {
    let main = Main::start();
    let mut attacker = process(&main, 3);
    let mut honest = process(&main, 4);

    // The process makes a callback for its reply and keeps the receiving end, never reads it, and
    // fills the socket with answers of its own.
    let (unread, _receiver) =
        ProfileCallback::<Result<(), Error>>::new_blocking(ProfilerChan(None)).expect("a callback");
    let filler = unread.clone();
    fill(move || filler.send(Ok(())).is_ok());

    // One request whose answer is that callback.
    attacker
        .registry
        .supports_session(SessionMode::Inline, unread);
    // Its gate had passed it on, and the main thread answers it.
    wait_until("the request", || attacker.record.has_passed("webxr"));

    // The window goes on, and another process's request is answered.
    main.keeps_drawing();
    assert!(is_supported(&ask_if_supported(&mut honest)));
    assert_eq!(attacker.record.refused(), 0);
}

#[test]
fn check_38_a_callback_that_the_process_never_reads_does_not_stop_the_main_thread() {
    let main = Main::start();
    let mut attacker = process(&main, 3);
    let mut honest = process(&main, 4);

    let (unread, unread_end) = GenericCallback::<()>::new_blocking().expect("a callback");
    let filler = unread.clone();
    fill(move || filler.send(()).is_ok());
    attacker
        .registry
        .set_device_change_callback(attacker.page, unread);

    // The honest process has a callback that it reads.
    let (changes, changed) = mpsc::channel();
    let reading = GenericCallback::new(move |_: Result<(), _>| {
        let _ = changes.send(());
    })
    .expect("a callback");
    honest
        .registry
        .set_device_change_callback(honest.page, reading);
    wait_until("both callbacks", || {
        attacker.record.has_passed("webxr") && honest.record.has_passed("webxr")
    });

    // The device changes: the main thread tells each callback, and does not wait for the one that
    // nobody reads. (A change that the main thread polls before it has read the callbacks tells
    // nobody, so it is repeated until the honest process is told.)
    let start = Instant::now();
    loop {
        main.changed.store(true, Ordering::SeqCst);
        if changed.recv_timeout(Duration::from_millis(200)).is_ok() {
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "the honest process's callback was not told within 10 seconds"
        );
    }
    main.keeps_drawing();
    assert!(is_supported(&ask_if_supported(&mut honest)));
    // And a second change is told, too: the thread that waits for the attacker is not the one
    // that tells the honest process.
    while changed.try_recv().is_ok() {}
    main.changed.store(true, Ordering::SeqCst);
    changed
        .recv_timeout(Duration::from_secs(5))
        .expect("the honest process's callback is told again");
    assert_eq!(attacker.record.refused(), 0);

    // The thread of the gate that tells the process's callbacks ends with the process, also the
    // one that waits for an attacker who has gone (its send fails once nobody holds the other end).
    #[cfg(target_os = "linux")]
    assert_eq!(threads_named("Gate:webxr-chan"), 2);
    drop(unread_end);
    drop(attacker);
    drop(honest);
    #[cfg(target_os = "linux")]
    wait_until("the threads of the gates to end", || {
        threads_named("Gate:webxr-chan") == 0
    });
}

/// How many threads of this program have this name (the first 15 bytes of it: Linux cuts a
/// thread's name there).
#[cfg(target_os = "linux")]
fn threads_named(name: &str) -> usize {
    let name = &name[..name.len().min(15)];
    std::fs::read_dir("/proc/self/task")
        .expect("the threads")
        .filter_map(Result::ok)
        .filter_map(|task| std::fs::read_to_string(task.path().join("comm")).ok())
        .filter(|comm| comm.trim_end() == name)
        .count()
}

#[test]
fn check_38_a_session_that_is_made_after_the_process_ended_is_ended() {
    let main = Main::start();
    let mut mine = process(&main, 3);

    // The main thread is in the middle of making the process's session...
    main.hold.store(true, Ordering::SeqCst);
    let _answer = ask_for_a_session(&mut mine);
    wait_until("the registry to be making the session", || {
        main.inside.load(Ordering::SeqCst)
    });
    // ... and the process ends: the gate ends, and lets go of what it knows the process to have,
    // which does not yet include this session.
    drop(mine);
    thread::sleep(Duration::from_millis(500));
    main.hold.store(false, Ordering::SeqCst);

    // The session is made, and the gate (whose answer thread gets it) ends it at once.
    wait_until("the session to be made", || {
        main.made.load(Ordering::SeqCst) == 1
    });
    wait_until("the session to end", || main.live() == 0);
}

#[test]
fn check_38_inline_sessions_are_bounded_and_end_when_the_process_ends() {
    let main = Main::start();
    let mut mine = process(&main, 3);

    // As many sessions as the process may have are granted; the next is refused as "no device".
    let mut sessions = Vec::new();
    for _ in 0..MOST_SESSIONS {
        sessions.push(answer(&ask_for_a_session(&mut mine)).expect("a session"));
    }
    assert_eq!(main.live(), MOST_SESSIONS);
    match answer(&ask_for_a_session(&mut mine)) {
        Err(Error::NoMatchingDevice) => {},
        Err(other) => panic!("another error: {other:?}"),
        Ok(_) => panic!("a session over the limit"),
    }
    assert_eq!(main.live(), MOST_SESSIONS, "the refused request made one");
    assert_eq!(mine.record.refused(), 1);

    // A session that the process ends itself (on a channel of its own that the gate does not read)
    // leaves room for another.
    let mut ending = sessions.remove(0);
    ending.end_session();
    wait_until("the session's end", || main.live() == MOST_SESSIONS - 1);
    let start = Instant::now();
    loop {
        match answer(&ask_for_a_session(&mut mine)) {
            Ok(session) => {
                sessions.push(session);
                break;
            },
            Err(_) => {
                // The session's thread had not let go of its channel yet.
                assert!(start.elapsed() < Duration::from_secs(5), "no room for 5 s");
                thread::sleep(Duration::from_millis(20));
            },
        }
    }
    assert_eq!(main.live(), MOST_SESSIONS);

    // The process ends: every sender of its registry goes, the gate ends, and with it the
    // sessions that the process still had (the sessions are threads of the first process).
    drop(mine);
    wait_until("the sessions to end with the process", || main.live() == 0);
    drop(sessions);
}
