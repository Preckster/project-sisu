/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Unit tests exercising Servo API functionality with multiprocess mode enabled.
//!
//! Since all Servo tests must run serially on the same thread, it is important
//! that tests never panic. In order to ensure this, use `anyhow::ensure!` instead
//! of `assert!` for test assertions. `ensure!` will produce a `Result::Err` in
//! place of panicking.
//!
//! Servo can only be started once in a process, so the test program runs the one test that is
//! named on its command line, as `nextest` does, and runs each test in a program of its own when
//! none is named.

mod common;

use std::cell::{Cell, RefCell};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine;
use common::{
    ServoTest, WebViewDelegateImpl, evaluate_javascript, wait_for_webview_scene_to_be_up_to_date,
};
use http::header::{CONTENT_TYPE, HeaderValue};
use http_body_util::combinators::BoxBody;
use hyper::body::{Bytes, Incoming};
use hyper::{Request as HyperRequest, Response as HyperResponse};
use net::test_util::{Server, make_body, make_server};
use preck_broker::Shown;
use preck_broker::trail::{self, Step, Told};
use servo::profile_traits::mem::MemoryReportResult;
use servo::{
    ContentProcessParameters, JSValue, LoadStatus, ServoDelegate, ServoError, WebResourceLoad,
    WebResourceResponse, WebView, WebViewBuilder, WebViewDelegate, run_content_process,
};
use servo_base::generic_channel::GenericCallback;
use servo_base::id::PipelineId;
use servo_config::{opts, prefs};
use url::Url;

/// The tests of this program, by the name `nextest` gives them.
const TESTS: &[(&str, fn())] = &[
    (
        "test_multiprocess_preference_observer",
        test_multiprocess_preference_observer,
    ),
    ("test_notify_crashed", test_notify_crashed),
    (
        "test_multiprocess_webrtc_follows_the_proxy",
        test_multiprocess_webrtc_follows_the_proxy,
    ),
    (
        "test_frame_with_cancelled_load_in_one_process",
        test_frame_with_cancelled_load_in_one_process,
    ),
    (
        "test_frame_with_cancelled_load_in_several_processes",
        test_frame_with_cancelled_load_in_several_processes,
    ),
    (
        "test_a_frame_cannot_take_the_next_page_in_one_process",
        test_a_frame_cannot_take_the_next_page_in_one_process,
    ),
    (
        "test_a_frame_cannot_take_the_next_page_in_several_processes",
        test_a_frame_cannot_take_the_next_page_in_several_processes,
    ),
    (
        "test_a_frame_cannot_take_the_next_page_of_another_site_in_one_process",
        test_a_frame_cannot_take_the_next_page_of_another_site_in_one_process,
    ),
    (
        "test_a_frame_cannot_take_the_next_page_of_another_site_in_several_processes",
        test_a_frame_cannot_take_the_next_page_of_another_site_in_several_processes,
    ),
    (
        "test_a_frame_cannot_take_the_next_page_of_its_frame_in_one_process",
        test_a_frame_cannot_take_the_next_page_of_its_frame_in_one_process,
    ),
    (
        "test_a_frame_cannot_take_the_next_page_of_its_frame_in_several_processes",
        test_a_frame_cannot_take_the_next_page_of_its_frame_in_several_processes,
    ),
    (
        "test_frames_of_a_left_page_are_told_in_one_process",
        test_frames_of_a_left_page_are_told_in_one_process,
    ),
    (
        "test_frames_of_a_left_page_are_told_in_several_processes",
        test_frames_of_a_left_page_are_told_in_several_processes,
    ),
    (
        "test_beforeunload_of_a_page_that_goes_on_in_one_process",
        test_beforeunload_of_a_page_that_goes_on_in_one_process,
    ),
    (
        "test_beforeunload_of_a_page_that_goes_on_in_several_processes",
        test_beforeunload_of_a_page_that_goes_on_in_several_processes,
    ),
    (
        "test_the_last_handlers_run_on_quitting_in_one_process",
        test_the_last_handlers_run_on_quitting_in_one_process,
    ),
    (
        "test_the_last_handlers_run_on_quitting_in_several_processes",
        test_the_last_handlers_run_on_quitting_in_several_processes,
    ),
    (
        "test_endless_last_handlers_do_not_hold_the_browser_open_in_one_process",
        test_endless_last_handlers_do_not_hold_the_browser_open_in_one_process,
    ),
    (
        "test_endless_last_handlers_do_not_hold_the_browser_open_in_several_processes",
        test_endless_last_handlers_do_not_hold_the_browser_open_in_several_processes,
    ),
    (
        "test_a_stuck_last_handler_does_not_hold_the_browser_open_in_one_process",
        test_a_stuck_last_handler_does_not_hold_the_browser_open_in_one_process,
    ),
    (
        "test_a_stuck_last_handler_does_not_hold_the_browser_open_in_several_processes",
        test_a_stuck_last_handler_does_not_hold_the_browser_open_in_several_processes,
    ),
    (
        "test_frames_in_a_frame_that_goes_on_are_told_in_one_process",
        test_frames_in_a_frame_that_goes_on_are_told_in_one_process,
    ),
    (
        "test_frames_in_a_frame_that_goes_on_are_told_in_several_processes",
        test_frames_in_a_frame_that_goes_on_are_told_in_several_processes,
    ),
    (
        "test_frames_of_a_tab_closed_by_the_embedder_are_told_in_one_process",
        test_frames_of_a_tab_closed_by_the_embedder_are_told_in_one_process,
    ),
    (
        "test_frames_of_a_tab_closed_by_the_embedder_are_told_in_several_processes",
        test_frames_of_a_tab_closed_by_the_embedder_are_told_in_several_processes,
    ),
    (
        "test_frames_of_a_tab_closed_by_the_page_are_told_in_one_process",
        test_frames_of_a_tab_closed_by_the_page_are_told_in_one_process,
    ),
    (
        "test_frames_of_a_tab_closed_by_the_page_are_told_in_several_processes",
        test_frames_of_a_tab_closed_by_the_page_are_told_in_several_processes,
    ),
    (
        "test_a_frame_that_does_not_answer_holds_nothing_up_in_one_process",
        test_a_frame_that_does_not_answer_holds_nothing_up_in_one_process,
    ),
    (
        "test_a_frame_that_does_not_answer_holds_nothing_up_in_several_processes",
        test_a_frame_that_does_not_answer_holds_nothing_up_in_several_processes,
    ),
    (
        "test_fonts_of_pages_that_go_in_one_process",
        test_fonts_of_pages_that_go_in_one_process,
    ),
    (
        "test_fonts_of_pages_that_go_in_several_processes",
        test_fonts_of_pages_that_go_in_several_processes,
    ),
    #[cfg(all(target_os = "linux", feature = "media-gstreamer"))]
    ("test_media_process", test_media_process),
    #[cfg(all(target_os = "linux", feature = "media-gstreamer"))]
    (
        "test_media_process_that_does_not_answer",
        test_media_process_that_does_not_answer,
    ),
    #[cfg(all(target_os = "linux", feature = "media-gstreamer"))]
    (
        "test_media_process_of_the_other_page",
        test_media_process_of_the_other_page,
    ),
    #[cfg(all(target_os = "linux", feature = "media-gstreamer"))]
    (
        "test_media_process_that_ends_by_itself",
        test_media_process_that_ends_by_itself,
    ),
    (
        "test_records_are_told_what_a_tab_shows",
        test_records_are_told_what_a_tab_shows,
    ),
    (
        "test_bitmaprenderer_after_an_empty_bitmap_in_one_process",
        test_bitmaprenderer_after_an_empty_bitmap_in_one_process,
    ),
    (
        BITMAPRENDERER_IN_SEVERAL_PROCESSES,
        test_bitmaprenderer_after_an_empty_bitmap_in_several_processes,
    ),
    (
        "test_bitmaprenderer_canvases_that_go_in_one_process",
        test_bitmaprenderer_canvases_that_go_in_one_process,
    ),
    (
        CANVASES_THAT_GO_IN_SEVERAL_PROCESSES,
        test_bitmaprenderer_canvases_that_go_in_several_processes,
    ),
];

/// The name of the environment variable that tells a content process where to write down its
/// process id. The content processes of a test are this program again, and they inherit it.
const CONTENT_PROCESS_LIST_VARIABLE: &str = "SERVO_TEST_CONTENT_PROCESS_LIST";

fn test_multiprocess_preference_observer() {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = true;
        builder.opts(opts)
    });

    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(delegate.clone())
        .build();

    let result = evaluate_javascript(&servo_test, webview.clone(), "window.ServoTestUtils");
    assert_eq!(result, Ok(JSValue::Undefined));

    let mut prefs = prefs::get().clone();
    prefs.dom_servo_helpers_enabled = true;
    prefs::set(prefs);

    delegate.load_status_changed.set(false);
    webview.reload();
    servo_test.spin(move || !delegate.load_status_changed.get());

    let result = evaluate_javascript(&servo_test, webview.clone(), "window.ServoTestUtils");
    assert!(matches!(result, Ok(JSValue::Object(..))));
}

/// Rule XP12 of `docs/design/proxy.md`: every content process that is there learns that a proxy
/// was set, one that starts afterwards too. A build without WebRTC cannot open a connection, and
/// then only the refusal is looked at.
fn test_multiprocess_webrtc_follows_the_proxy() {
    const MAKE: &str = "try { window.made = new RTCPeerConnection(); 'made' } \
                        catch (e) { e.name + ': ' + e.message }";
    const STATE: &str = "window.made.signalingState";
    const OFF: &str = "NotSupportedError: WebRTC is off while a proxy is set";

    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = true;
        let mut preferences = servo::Preferences::default();
        preferences.dom_webrtc_enabled = true;
        builder.opts(opts).preferences(preferences)
    });
    let open = |title: &str| {
        let delegate = Rc::new(WebViewDelegateImpl::default());
        let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
            .url(page(title))
            .delegate(delegate)
            .build();
        assert!(wait_for_title(&servo_test, &webview, title));
        webview
    };
    let answers = |webview: &servo::WebView, script: &str, wanted: &str| {
        let start = Instant::now();
        loop {
            let answer = evaluate_javascript(&servo_test, webview.clone(), script);
            if answer == Ok(JSValue::String(wanted.into())) {
                return;
            }
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "{script}: {answer:?}, not {wanted}"
            );
            spin_for_at_most(&servo_test, Duration::from_millis(100), || true);
        }
    };
    let set_proxy = |mode: &str| {
        let mut preferences = prefs::get().clone();
        preferences.network_proxy_mode = mode.into();
        preferences.network_proxy_url = "http://127.0.0.1:1".into();
        prefs::set(preferences);
    };

    let tabs = [open("first"), open("second")];
    // "made", or why this build has no WebRTC.
    let before = evaluate_javascript(&servo_test, tabs[0].clone(), MAKE);
    let Ok(JSValue::String(before)) = before else {
        panic!("{before:?}");
    };
    assert_ne!(before, OFF);
    let made = before == "made";
    for tab in &tabs {
        answers(tab, MAKE, &before);
        if made {
            answers(tab, STATE, "stable");
        }
    }

    set_proxy("manual");
    for tab in &tabs {
        if made {
            answers(tab, STATE, "closed");
        }
        answers(tab, MAKE, OFF);
    }
    answers(&open("third"), MAKE, OFF);

    set_proxy("none");
    for tab in &tabs {
        answers(tab, MAKE, &before);
    }
}

/// The process ids that the content processes started so far have written down (see
/// [`write_down_content_process`]), in the order they were started.
fn content_processes(list: &Path) -> Vec<u32> {
    let mut found: Vec<(std::time::SystemTime, u32)> = std::fs::read_dir(list)
        .expect("The list of content processes should be readable")
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let pid = entry.file_name().to_str()?.parse().ok()?;
            Some((entry.metadata().ok()?.modified().ok()?, pid))
        })
        .collect();
    found.sort();
    found.into_iter().map(|(_, pid)| pid).collect()
}

/// End a process at once, without any chance to say goodbye (`SIGKILL`; `taskkill /F` on Windows).
fn kill(pid: u32) {
    #[cfg(unix)]
    let status = Command::new("kill").args(["-9", &pid.to_string()]).status();
    #[cfg(windows)]
    let status = Command::new("taskkill")
        .args(["/F", "/PID", &pid.to_string()])
        .status();
    assert!(
        status.is_ok_and(|status| status.success()),
        "Could not kill process {pid}"
    );
}

/// Send a signal to a process.
#[cfg(all(target_os = "linux", feature = "media-gstreamer"))]
fn signal(pid: u32, signal: &str) {
    let status = Command::new("kill")
        .args([signal, &pid.to_string()])
        .status();
    assert!(
        status.is_ok_and(|status| status.success()),
        "Could not send {signal} to process {pid}"
    );
}

/// A page that has `title` as its title. A page from a `data:` URL has no site, so each tab
/// that shows one gets a content process of its own.
fn page(title: &str) -> Url {
    Url::parse(&format!(
        "data:text/html,<title>{title}</title><body>{title}</body>"
    ))
    .expect("The URL of the page should be valid")
}

/// Spin Servo's event loop while `keep_waiting` holds, but not longer than `limit`. Returns whether
/// it stopped because the time was up.
fn spin_for_at_most(
    servo_test: &ServoTest,
    limit: Duration,
    keep_waiting: impl Fn() -> bool,
) -> bool {
    let start = Instant::now();
    servo_test.spin(|| keep_waiting() && start.elapsed() < limit);
    start.elapsed() >= limit
}

/// Issue #88: a content process that is killed is reported to the embedder, once, for the tab that
/// had its page in it and for no other tab, and that tab can be loaded again.
fn test_notify_crashed() {
    let list = PathBuf::from(
        std::env::var(CONTENT_PROCESS_LIST_VARIABLE)
            .expect("The test program should have been started with a list of content processes"),
    );

    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = true;
        opts.hard_fail = false;
        builder.opts(opts)
    });

    // Two tabs, each in a content process of its own. The process of the first tab is the one
    // that is there when the first tab has loaded; the process of the second is the next one.
    let delegate_a = Rc::new(WebViewDelegateImpl::default());
    let tab_a = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(page("tab A"))
        .delegate(delegate_a.clone())
        .build();
    let result = evaluate_javascript(&servo_test, tab_a.clone(), "document.title");
    assert_eq!(result, Ok(JSValue::String("tab A".into())));
    let before_b = content_processes(&list);

    let delegate_b = Rc::new(WebViewDelegateImpl::default());
    let tab_b = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(page("tab B"))
        .delegate(delegate_b.clone())
        .build();
    let result = evaluate_javascript(&servo_test, tab_b.clone(), "document.title");
    assert_eq!(result, Ok(JSValue::String("tab B".into())));
    let after_b = content_processes(&list);

    let process_a = *before_b
        .last()
        .expect("Tab A should have a content process");
    assert!(
        after_b.len() > before_b.len(),
        "Tab B should have a content process of its own: {before_b:?} then {after_b:?}"
    );
    assert_eq!(delegate_a.crashes.get() + delegate_b.crashes.get(), 0);

    kill(process_a);

    // The embedder is told within the time that a request to the tab is given in the probe.
    let timed_out = spin_for_at_most(&servo_test, Duration::from_secs(5), || {
        delegate_a.crashes.get() == 0
    });
    assert!(
        !timed_out,
        "notify_crashed was not called within 5 seconds of the kill"
    );

    // Not twice, and not for the other tab: wait a while for anything that is still on its way.
    spin_for_at_most(&servo_test, Duration::from_secs(2), || true);
    assert_eq!(
        delegate_a.crashes.get(),
        1,
        "notify_crashed should be called once for the tab whose process was killed"
    );
    assert_eq!(
        delegate_b.crashes.get(),
        0,
        "notify_crashed should not be called for the other tab"
    );

    // The tab that crashed can be loaded again, and the other one never stopped working.
    tab_a.load(page("tab A again"));
    assert!(
        wait_for_title(&servo_test, &tab_a, "tab A again"),
        "The tab should load a page again after its content process was killed"
    );
    assert!(wait_for_title(&servo_test, &tab_b, "tab B"));
    assert_eq!(delegate_a.crashes.get(), 1);
    assert_eq!(delegate_b.crashes.get(), 0);
}

/// Whether the title of the page in `webview` is `title` within 10 seconds. A page that is still
/// loading, or the crash page that it replaces, has another title.
fn wait_for_title(servo_test: &ServoTest, webview: &servo::WebView, title: &str) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(10) {
        let result = evaluate_javascript(servo_test, webview.clone(), "document.title");
        if result == Ok(JSValue::String(title.into())) {
            return true;
        }
        spin_for_at_most(servo_test, Duration::from_millis(100), || true);
    }
    false
}

/// The sockets that a process holds, as the names that `/proc` gives them.
#[cfg(all(target_os = "linux", feature = "media-gstreamer"))]
fn sockets(process: u32) -> std::collections::BTreeSet<PathBuf> {
    std::fs::read_dir(format!("/proc/{process}/fd"))
        .expect("The descriptors of the process should be readable")
        .filter_map(|entry| std::fs::read_link(entry.ok()?.path()).ok())
        .filter(|target| target.to_string_lossy().starts_with("socket:"))
        .collect()
}

/// Whether `script` comes to answer `true` within 10 seconds. (`nextest` ends a test that is
/// too slow without its message; `.config/nextest.toml` gives the tests of media processes 60.)
fn comes_true(servo_test: &ServoTest, webview: &servo::WebView, script: &str) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(10) {
        if evaluate_javascript(servo_test, webview.clone(), script) == Ok(JSValue::Boolean(true)) {
            return true;
        }
        spin_for_at_most(servo_test, Duration::from_millis(100), || true);
    }
    false
}

/// A page that can play a clip, in a locked-down content process whose players run in a media
/// process.
#[cfg(all(target_os = "linux", feature = "media-gstreamer"))]
struct MediaPage {
    servo_test: ServoTest,
    webview: WebView,
    delegate: Rc<WebViewDelegateImpl>,
    server: Server,
    /// The address of the page.
    url: Url,
    /// Where the content processes write down their process ids.
    list: PathBuf,
}

#[cfg(all(target_os = "linux", feature = "media-gstreamer"))]
fn media_page() -> MediaPage {
    let list = PathBuf::from(
        std::env::var(CONTENT_PROCESS_LIST_VARIABLE)
            .expect("The test program should have been started with a list of content processes"),
    );
    // Over HTTP: the picture of a clip from a `file:` URL taints the canvas, which then cannot
    // be read.
    static PAGE: &str = r#"<!doctype html><title>media</title><body><script>
        function play() {
            window.video = document.body.appendChild(document.createElement("video"));
            window.started = performance.now();
            video.onended = () => { window.seconds = (performance.now() - started) / 1000; };
            video.src = "clip.webm";
            video.play();
        }
        function drawn() {
            const canvas = document.createElement("canvas");
            canvas.width = video.videoWidth;
            canvas.height = video.videoHeight;
            const context = canvas.getContext("2d");
            context.drawImage(video, 0, 0);
            const data = context.getImageData(0, 0, canvas.width, canvas.height).data;
            return data.some((value, i) => i % 4 != 3 && value > 32);
        }
        </script>"#;
    let clip = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/wpt/tests/media/movie_5.webm"),
    )
    .expect("The clip should be read");

    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = true;
        opts.sandbox = true;
        opts.hard_fail = false;
        let mut prefs = prefs::Preferences::default();
        prefs.media_process_enabled = true;
        builder.opts(opts).preferences(prefs)
    });
    // After Servo: the server takes its async runtime, which only Servo may start.
    let (server, url) = make_server(
        move |request: HyperRequest<Incoming>,
              response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            let (kind, body) = match request.uri().path() {
                "/clip.webm" => ("video/webm", clip.clone()),
                _ => ("text/html", PAGE.as_bytes().to_vec()),
            };
            response
                .headers_mut()
                .insert(CONTENT_TYPE, HeaderValue::from_static(kind));
            *response.body_mut() = make_body(body);
        },
    );
    let url = url.url().into_url();
    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(url.clone())
        .delegate(delegate.clone())
        .build();
    assert!(wait_for_title(&servo_test, &webview, "media"));

    MediaPage {
        servo_test,
        webview,
        delegate,
        server,
        url,
        list,
    }
}

/// The plug-ins of the media library that this process has in its memory.
#[cfg(all(target_os = "linux", feature = "media-gstreamer"))]
fn mapped_plugins() -> Vec<String> {
    std::fs::read_to_string("/proc/self/maps")
        .expect("The memory maps of this process should be readable")
        .lines()
        .filter(|line| line.contains("/gstreamer-1.0/") && line.ends_with(".so"))
        .map(str::to_owned)
        .collect()
}

/// Whether a process is gone within 3 seconds.
#[cfg(all(target_os = "linux", feature = "media-gstreamer"))]
fn goes_away(servo_test: &ServoTest, process: u32) -> bool {
    let process = PathBuf::from(format!("/proc/{process}"));
    let start = Instant::now();
    while process.exists() && start.elapsed() < Duration::from_secs(3) {
        spin_for_at_most(servo_test, Duration::from_millis(100), || true);
    }
    !process.exists()
}

/// Issue #460: with the preference, the players of a locked-down content process run in a media
/// process. `canPlayType` is answered without one; a clip with sound plays to its end, with its
/// picture in the page; the first process holds no end of the channel; and after the media
/// process is killed the element gets an error and the next one a new process.
#[cfg(all(target_os = "linux", feature = "media-gstreamer"))]
fn test_media_process() {
    let MediaPage {
        servo_test,
        webview,
        delegate,
        server,
        list,
        ..
    } = media_page();

    let can_play = evaluate_javascript(
        &servo_test,
        webview.clone(),
        r#"document.createElement("video").canPlayType('video/webm; codecs="vp8, vorbis"')"#,
    );
    assert_eq!(can_play, Ok(JSValue::String("probably".into())));
    // The table it is answered from was made without loading a plug-in.
    assert_eq!(mapped_plugins(), Vec::<String>::new());
    let before = content_processes(&list);
    let held: Vec<_> = before.iter().map(|process| sockets(*process)).collect();

    let _ = evaluate_javascript(&servo_test, webview.clone(), "play()");
    assert!(comes_true(&servo_test, &webview, "video.currentTime > 0"));
    let started: Vec<u32> = content_processes(&list)
        .into_iter()
        .filter(|process| !before.contains(process))
        .collect();
    assert_eq!(
        started.len(),
        1,
        "One media process should have been started"
    );
    let media = started[0];
    let mine = sockets(std::process::id());
    let theirs = sockets(media);
    assert!(!theirs.is_empty());
    assert!(
        mine.is_disjoint(&theirs),
        "The first process holds {:?} of the media process",
        mine.intersection(&theirs).collect::<Vec<_>>()
    );
    // The other ends of the channel are the page's content process's: the two ends of a pair
    // of sockets are two sockets, so the media process has neither. Taken before the page makes
    // a canvas, whose channel the first process rightly holds too.
    let gained: std::collections::BTreeSet<PathBuf> = before
        .iter()
        .zip(&held)
        .flat_map(|(process, held)| &sockets(*process) - held)
        .collect();
    assert!(!gained.is_empty());
    assert!(
        mine.is_disjoint(&gained),
        "The first process holds {:?} of what the content process was given",
        mine.intersection(&gained).collect::<Vec<_>>()
    );

    assert!(
        // The `ended` event, not the attribute: the clip's container names a duration that is a
        // little longer than its last sample.
        comes_true(&servo_test, &webview, "window.seconds > 0"),
        "The clip should play to its end: {:?}",
        evaluate_javascript(
            &servo_test,
            webview.clone(),
            "`error ${video.error && video.error.message}, readyState ${video.readyState}, \
             at ${video.currentTime} of ${video.duration}, ended ${video.ended}`"
        )
    );
    let seconds = evaluate_javascript(&servo_test, webview.clone(), "window.seconds");
    let duration = evaluate_javascript(&servo_test, webview.clone(), "video.duration");
    let (Ok(JSValue::Number(seconds)), Ok(JSValue::Number(duration))) = (seconds, duration) else {
        panic!("The end and the duration should be known");
    };
    assert!(
        seconds > duration * 0.9 && seconds < duration * 1.5 + 2.0,
        "The clip of {duration} s should play at the clock's pace, not in {seconds} s"
    );
    assert!(
        comes_true(&servo_test, &webview, "drawn()"),
        "The picture should be in the page: {:?}",
        evaluate_javascript(
            &servo_test,
            webview.clone(),
            "`${video.videoWidth}x${video.videoHeight}, readyState ${video.readyState}, drawn ${\
             (() => { try { return drawn(); } catch (error) { return error; } })()}`"
        )
    );

    kill(media);
    assert!(
        comes_true(&servo_test, &webview, "video.error !== null"),
        "The element should get an error when its media process is killed"
    );
    let _ = evaluate_javascript(&servo_test, webview.clone(), "window.seconds = 0; play()");
    assert!(
        comes_true(&servo_test, &webview, "video.currentTime > 0.5"),
        "The next element should play in a new media process"
    );
    assert_eq!(delegate.crashes.get(), 0);
    server.close();
}

/// Issue #460: a media process that stops answering is reported by its content process and
/// ended by the first process. It is stopped, not killed: it keeps its ends of every channel,
/// so only the report can end it.
#[cfg(all(target_os = "linux", feature = "media-gstreamer"))]
fn test_media_process_that_does_not_answer() {
    let MediaPage {
        servo_test,
        webview,
        delegate: _delegate,
        server,
        list,
        ..
    } = media_page();
    let before = content_processes(&list);

    let _ = evaluate_javascript(&servo_test, webview.clone(), "play()");
    assert!(comes_true(&servo_test, &webview, "video.currentTime > 0.5"));
    let media = *content_processes(&list)
        .iter()
        .find(|process| !before.contains(process))
        .expect("A media process should have been started");

    signal(media, "-STOP");
    assert!(
        comes_true(&servo_test, &webview, "video.error !== null"),
        "The element should get an error when its media process does not answer"
    );
    assert!(
        goes_away(&servo_test, media),
        "The first process should end a media process that is reported lost"
    );
    server.close();
}

/// Issue #460: the first process ends and collects a media process that has ended, also when no
/// report of it can come: the page's content process is stopped.
#[cfg(all(target_os = "linux", feature = "media-gstreamer"))]
fn test_media_process_that_ends_by_itself() {
    let MediaPage {
        servo_test,
        webview,
        delegate: _delegate,
        server,
        list,
        ..
    } = media_page();
    let before = content_processes(&list);

    let _ = evaluate_javascript(&servo_test, webview.clone(), "play()");
    assert!(comes_true(&servo_test, &webview, "video.currentTime > 0.5"));
    let media = *content_processes(&list)
        .iter()
        .find(|process| !before.contains(process))
        .expect("A media process should have been started");

    for process in &before {
        signal(*process, "-STOP");
    }
    kill(media);
    let collected = goes_away(&servo_test, media);
    let there = before
        .iter()
        .all(|process| PathBuf::from(format!("/proc/{process}")).exists());
    for process in &before {
        signal(*process, "-CONT");
    }
    assert!(
        collected,
        "The first process should collect a media process that ended"
    );
    assert!(there, "The content process should still be there");
    server.close();
}

/// Issue #460: a report ends the media process of the content process that made it, and no
/// other.
#[cfg(all(target_os = "linux", feature = "media-gstreamer"))]
fn test_media_process_of_the_other_page() {
    let MediaPage {
        servo_test,
        webview,
        delegate,
        server,
        url,
        list,
    } = media_page();
    // A second tab has an event loop, and so a content process, of its own.
    let other = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(url)
        .delegate(delegate.clone())
        .build();
    assert!(wait_for_title(&servo_test, &other, "media"));

    let start_playing = |webview: &WebView| {
        let before = content_processes(&list);
        let _ = evaluate_javascript(&servo_test, webview.clone(), "play()");
        assert!(comes_true(&servo_test, webview, "video.currentTime > 0.5"));
        let started: Vec<u32> = content_processes(&list)
            .into_iter()
            .filter(|process| !before.contains(process))
            .collect();
        assert_eq!(started.len(), 1, "Each page should get a media process");
        started[0]
    };
    let media = start_playing(&webview);
    let other_media = start_playing(&other);
    // The clip is short: the other one waits while the first is found not to answer.
    let _ = evaluate_javascript(
        &servo_test,
        other.clone(),
        "video.pause(); window.paused = video.currentTime",
    );

    signal(media, "-STOP");
    assert!(comes_true(&servo_test, &webview, "video.error !== null"));
    assert!(goes_away(&servo_test, media));

    let _ = evaluate_javascript(&servo_test, other.clone(), "video.play()");
    assert!(
        comes_true(
            &servo_test,
            &other,
            "video.currentTime > window.paused + 0.5"
        ),
        "The other page should play on in its own media process"
    );
    assert_eq!(
        evaluate_javascript(&servo_test, other, "video.error === null"),
        Ok(JSValue::Boolean(true))
    );
    assert!(PathBuf::from(format!("/proc/{other_media}")).exists());
    server.close();
}

/// The host whose loads [`CancellingDelegate`] cancels. It does not exist.
const CANCELLED_HOST: &str = "cancelled.invalid";

/// Cancels every load from [`CANCELLED_HOST`], as a content blocker does.
#[derive(Default)]
struct CancellingDelegate {
    /// The paths of the loads that were cancelled.
    cancelled: RefCell<Vec<String>>,
}

impl WebViewDelegate for CancellingDelegate {
    fn notify_new_frame_ready(&self, webview: WebView) {
        webview.paint();
    }

    fn load_web_resource(&self, _webview: WebView, load: WebResourceLoad) {
        let url = load.request.url.clone().into_url();
        if url.host_str() == Some(CANCELLED_HOST) {
            self.cancelled.borrow_mut().push(url.path().to_owned());
            load.intercept(WebResourceResponse::new(url)).cancel();
        }
    }
}

/// Issue #853: a page with a frame whose load the embedder cancels finishes loading and gets its
/// `load` event, whoever sent the frame there.
fn test_frame_with_cancelled_load(multiprocess: bool) {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = multiprocess;
        builder.opts(opts)
    });

    for (path, frame) in [
        // The address that the frame has from the start.
        (
            "/from-the-start",
            "<iframe src='http://cancelled.invalid/from-the-start'></iframe>",
        ),
        // The page sends its frame on before it has finished loading.
        (
            "/by-the-page",
            "<iframe srcdoc='<p>a frame</p>'></iframe><script>\
             const frame = document.querySelector('iframe');\
             frame.removeAttribute('srcdoc');\
             frame.src = 'http://cancelled.invalid/by-the-page';</script>",
        ),
        // The frame goes on by itself: by a script, and by a link.
        (
            "/by-its-script",
            "<iframe srcdoc=\"<script>\
             location.href = 'http://cancelled.invalid/by-its-script';</script>\"></iframe>",
        ),
        (
            "/by-its-link",
            "<iframe srcdoc=\"<a href='http://cancelled.invalid/by-its-link'>a link</a>\
             <script>document.querySelector('a').click();</script>\"></iframe>",
        ),
    ] {
        let delegate = Rc::new(CancellingDelegate::default());
        let page = format!(
            "data:text/html,<!DOCTYPE html><title>loading</title>\
             <body onload=\"document.title = 'loaded'\">{frame}</body>"
        );
        let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
            .url(Url::parse(&page).expect("The URL of the page should be valid"))
            .delegate(delegate.clone())
            .build();
        let finished = !spin_for_at_most(&servo_test, Duration::from_secs(10), || {
            webview.load_status() != LoadStatus::Complete || delegate.cancelled.borrow().is_empty()
        });
        assert_eq!(*delegate.cancelled.borrow(), [path]);
        assert!(
            finished,
            "{path}: the page with the frame did not finish loading"
        );
        assert!(
            wait_for_title(&servo_test, &webview, "loaded"),
            "{path}: the page got no `load` event"
        );

        // Nothing of the cancelled load is left behind: a picture of the page waits until no load
        // is on its way in the tab.
        let taken = Rc::new(Cell::new(false));
        webview.take_screenshot(None, {
            let taken = taken.clone();
            move |result| taken.set(result.is_ok())
        });
        let pictured = !spin_for_at_most(&servo_test, Duration::from_secs(10), || !taken.get());
        assert!(
            pictured,
            "{path}: no picture of the page could be taken after its load"
        );
    }
}

fn test_frame_with_cancelled_load_in_one_process() {
    test_frame_with_cancelled_load(false);
}

fn test_frame_with_cancelled_load_in_several_processes() {
    test_frame_with_cancelled_load(true);
}

/// A document of [`frame_tree`]. Each one sends a beacon for what it is told, and also writes it
/// into the storage of its origin, which keeps the order among the documents of one thread.
const TOLD: &str = r#"<!DOCTYPE html><title>frames</title><body><script>
const who = new URLSearchParams(location.search).get('who');
const note = (what) => {
  navigator.sendBeacon(`/beacon/${who}-${what}`);
  localStorage.order = (localStorage.order || '') + `${who}-${what} `;
};
addEventListener('pagehide', (event) => note(`pagehide-${event.persisted}`));
document.addEventListener('visibilitychange', () => note(document.visibilityState));
addEventListener('pageshow', (event) => note(`pageshow-${event.persisted}`));
addEventListener('beforeunload', () => note('beforeunload'));
// A frame is not told this when the page around it is left or closed, so a beacon from here is
// one too many. `a` is left out: it is itself unloaded when it goes on to another page.
if (who !== 'top' && who !== 'a') {
  addEventListener('unload', () => note('unload'));
}
// Ignored while a page is being left. If it were not, it would take the listeners with it.
addEventListener('pagehide', () => document.open());
if (location.search.includes('hang') && who === 'c') {
  addEventListener('pagehide', () => { const end = Date.now() + 15000; while (Date.now() < end); });
}
const here = location.hostname;
const there = here === 'localhost' ? '127.0.0.1' : 'localhost';
const children = {top: [['a', here], ['c', there]], a: [['b', here]], c: [['d', there]],
  d: [['e', there]]}[who] || [];
const flags = ['hang', 'meddle', 'within'].filter((flag) => location.search.includes(flag))
  .map((flag) => `&${flag}`).join('');
// Tries to take the page around the frame for itself: with `meddle` the frames of the page try
// the tab, with `within` `b` tries the frame it is in. The page that comes next must not notice.
if (location.search.includes('meddle') ? who !== 'top' && who !== 'b'
    : location.search.includes('within') && who === 'b') {
  addEventListener('pagehide', () => {
    const page = who === 'b' ? parent : top;
    for (const attempt of [
      () => { page.location.href = '/frame?who=taken'; },
      () => {
        page.document.open();
        page.document.write('<title>taken</title>');
        page.document.close();
      },
      () => page.stop(),
    ]) {
      try { attempt(); } catch {}
    }
    note('meddled');
  });
}
addEventListener('DOMContentLoaded', () => {
  for (const [child, host] of children) {
    const frame = document.createElement('iframe');
    frame.src = `http://${host}:${location.port}/frame?who=${child}${flags}`;
    document.body.append(frame);
  }
});
</script>"#;

/// The documents of [`TOLD`]: `top` holds `a` and `c`, `a` holds `b`, `c` holds `d` and `d`
/// holds `e`. `a` and `b` are of the site of the page, `c` and `e` of another one, and `d` is of
/// the page's site again.
const DOCUMENTS: [&str; 6] = ["top", "a", "b", "c", "d", "e"];

type Beacons = Arc<Mutex<Vec<String>>>;

/// The server of [`TOLD`], the address of its page and of the empty one, and the beacons that
/// have reached it.
fn frame_tree() -> (Server, Url, Url, Beacons) {
    let beacons = Beacons::default();
    let received = beacons.clone();
    let (server, url) = make_server(
        move |request: HyperRequest<Incoming>,
              response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            let path = request.uri().path();
            if let Some(beacon) = path.strip_prefix("/beacon/") {
                received.lock().unwrap().push(beacon.to_owned());
            }
            let body = if path == "/empty" {
                "<!DOCTYPE html><title>empty</title>"
            } else {
                TOLD
            };
            response
                .headers_mut()
                .insert(CONTENT_TYPE, HeaderValue::from_static("text/html"));
            *response.body_mut() = make_body(body.as_bytes().to_vec());
        },
    );
    let mut base = url.url().into_url();
    base.set_host(Some("localhost")).unwrap();
    let page = base.join("page?who=top").unwrap();
    let empty = base.join("empty").unwrap();
    (server, page, empty, beacons)
}

/// Waits until each of `documents` has sent each of `told`, and gives what should not happen the
/// time to happen. Returns all beacons since the last call, sorted.
fn wait_for_beacons(
    servo_test: &ServoTest,
    beacons: &Beacons,
    documents: &[&str],
    told: &[&str],
) -> Vec<String> {
    let mut expected: Vec<String> = documents
        .iter()
        .flat_map(|who| told.iter().map(move |what| format!("{who}-{what}")))
        .collect();
    expected.sort();
    spin_for_at_most(servo_test, Duration::from_secs(8), || {
        let received = beacons.lock().unwrap();
        !expected.iter().all(|beacon| received.contains(beacon))
    });
    spin_for_at_most(servo_test, Duration::from_millis(500), || true);
    let mut received = std::mem::take(&mut *beacons.lock().unwrap());
    received.sort();
    assert_eq!(received, expected);
    received
}

fn string(servo_test: &ServoTest, webview: &WebView, script: &str) -> String {
    match evaluate_javascript(servo_test, webview.clone(), script) {
        Ok(JSValue::String(value)) => value,
        other => panic!("{script} gave {other:?}"),
    }
}

/// What the documents named in `among` wrote into the storage of `host`, in the order in which
/// they wrote it, which is then emptied.
fn order(servo_test: &ServoTest, page: &Url, host: &str, among: &[&str]) -> String {
    let mut url = page.join("empty").unwrap();
    url.set_host(Some(host)).unwrap();
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(url)
        .build();
    assert!(wait_for_title(servo_test, &webview, "empty"));
    let written = string(
        servo_test,
        &webview,
        "const order = localStorage.order || ''; localStorage.clear(); order",
    );
    written
        .split_whitespace()
        .filter(|line| among.contains(&line.split('-').next().unwrap()))
        .collect::<Vec<_>>()
        .join(" ")
}

/// A browser and [`frame_tree`], for the tests of issue #991.
struct FrameTest {
    servo_test: ServoTest,
    _server: Server,
    page: Url,
    empty: Url,
    beacons: Beacons,
}

/// What a document is told when its page is left or closed.
const LEFT: [&str; 2] = ["pagehide-true", "hidden"];

/// What a document is told when the page itself leaves it or closes: that, and `beforeunload`.
const CLOSED: [&str; 3] = ["beforeunload", "pagehide-true", "hidden"];

/// The order of `beforeunload` in the documents of the page's own site.
const PAGE_SITE_OUTER_FIRST: &str = "top-beforeunload a-beforeunload b-beforeunload";

/// The order in which the documents of the page's own site are told when the page is left or
/// closed.
const PAGE_SITE_INNER_FIRST: &str =
    "b-pagehide-true b-hidden a-pagehide-true a-hidden top-pagehide-true top-hidden";

impl FrameTest {
    fn new(multiprocess: bool) -> Self {
        let servo_test = ServoTest::new_with_builder(|builder| {
            let mut opts = opts::Opts::default();
            opts.multiprocess = multiprocess;
            let mut preferences = servo::Preferences::default();
            preferences.network_proxy_mode = "none".into();
            builder.opts(opts).preferences(preferences)
        });
        let (_server, page, empty, beacons) = frame_tree();
        Self {
            servo_test,
            _server,
            page,
            empty,
            beacons,
        }
    }

    /// The page in a new tab, with all its frames shown and nothing written down yet.
    fn open(&self) -> WebView {
        let webview = WebViewBuilder::new(
            self.servo_test.servo(),
            self.servo_test.rendering_context.clone(),
        )
        .url(self.page.clone())
        .build();
        self.wait_for(&DOCUMENTS, &["pageshow-false"]);
        self.order("localhost", &[]);
        self.order("127.0.0.1", &[]);
        webview
    }

    fn wait_for(&self, documents: &[&str], told: &[&str]) {
        wait_for_beacons(&self.servo_test, &self.beacons, documents, told);
    }

    fn order(&self, host: &str, among: &[&str]) -> String {
        order(&self.servo_test, &self.page, host, among)
    }

    /// `beforeunload` in tree order, and after it the rest, the innermost first.
    fn assert_unloaded_in_order(&self) {
        assert_eq!(
            self.order("localhost", &["top", "a", "b"]),
            format!("{PAGE_SITE_OUTER_FIRST} {PAGE_SITE_INNER_FIRST}")
        );
        assert_eq!(
            self.order("127.0.0.1", &["c", "e"]),
            "c-beforeunload e-beforeunload e-pagehide-true e-hidden c-pagehide-true c-hidden"
        );
    }

    /// The innermost first, also where a document of another site is between the two.
    fn assert_inner_first(&self) {
        assert_eq!(
            self.order("localhost", &["top", "a", "b"]),
            PAGE_SITE_INNER_FIRST
        );
        assert_eq!(
            self.order("127.0.0.1", &["c", "e"]),
            "e-pagehide-true e-hidden c-pagehide-true c-hidden"
        );
    }
}

/// Issue #991: the frames of a page that is left or taken back out of the history are told so, on
/// every level and of other sites too.
fn test_frames_of_a_left_page_are_told(multiprocess: bool) {
    let test = FrameTest::new(multiprocess);
    let webview = test.open();
    webview.load(test.empty.clone());
    test.wait_for(&DOCUMENTS, &LEFT);
    test.assert_inner_first();
    webview.go_back(1);
    test.wait_for(&DOCUMENTS, &["visible", "pageshow-true"]);
    let shown = test.order("localhost", &["top", "a", "b"]);
    for who in ["top", "a", "b"] {
        let at = |what: &str| shown.find(&format!("{who}-{what}")).unwrap();
        assert!(at("visible") < at("pageshow-true"), "{shown}");
    }
}

/// Issue #1140: a page that goes on to another gets `beforeunload` once, and so does each of its
/// frames, of every site and on every level.
fn test_beforeunload_of_a_page_that_goes_on(multiprocess: bool) {
    let test = FrameTest::new(multiprocess);
    let webview = test.open();
    let script = format!("location.href = '{}'; 'run'", test.empty);
    string(&test.servo_test, &webview, &script);
    test.wait_for(&DOCUMENTS, &CLOSED);
    test.assert_unloaded_in_order();
}

/// Issue #991: the frames in a frame that goes on to another page are told before it.
fn test_frames_in_a_frame_that_goes_on_are_told(multiprocess: bool) {
    let test = FrameTest::new(multiprocess);
    let webview = test.open();
    string(
        &test.servo_test,
        &webview,
        "document.querySelector('iframe').contentWindow.location = '/empty'; 'run'",
    );
    test.wait_for(&["a", "b"], &CLOSED);
    assert_eq!(
        test.order("localhost", &["top", "a", "b"]),
        "a-beforeunload b-beforeunload b-pagehide-true b-hidden a-pagehide-true a-hidden"
    );
}

/// Issue #991: the frames of a tab that the embedder closes are told so.
fn test_frames_of_a_tab_closed_by_the_embedder_are_told(multiprocess: bool) {
    let test = FrameTest::new(multiprocess);
    drop(test.open());
    test.wait_for(&DOCUMENTS, &CLOSED);
    test.assert_unloaded_in_order();
}

/// Issue #991: the frames of a page that closes itself are told so.
fn test_frames_of_a_tab_closed_by_the_page_are_told(multiprocess: bool) {
    let test = FrameTest::new(multiprocess);
    let webview = test.open();
    evaluate_javascript(&test.servo_test, webview.clone(), "window.close()").ok();
    test.wait_for(&DOCUMENTS, &CLOSED);
    assert_eq!(
        test.order("localhost", &["top", "a", "b"]),
        format!("{PAGE_SITE_OUTER_FIRST} {PAGE_SITE_INNER_FIRST}")
    );
}

/// Issue #991: whatever a frame does to the page around it in its `pagehide`, the next page
/// loads. The next page is of the page's own site and then of the other frames' site, so that
/// each kind of frame shares its script thread once.
fn test_a_frame_cannot_take_the_next_page(multiprocess: bool, host: &str) {
    let mut test = FrameTest::new(multiprocess);
    test.page.set_query(Some("who=top&meddle"));
    let webview = test.open();
    let mut next = test.empty.clone();
    next.set_host(Some(host)).unwrap();
    webview.load(next);
    assert_next_page_stays(&test, &webview, "document", &["a", "c"]);
}

/// The same for a frame that goes on to another page, and a frame in it.
fn test_a_frame_cannot_take_the_next_page_of_its_frame(multiprocess: bool) {
    let mut test = FrameTest::new(multiprocess);
    test.page.set_query(Some("who=top&within"));
    let webview = test.open();
    string(
        &test.servo_test,
        &webview,
        "document.querySelector('iframe').contentWindow.location = '/empty'; 'run'",
    );
    let frame = "document.querySelector('iframe').contentDocument";
    assert_next_page_stays(&test, &webview, frame, &["b"]);
}

/// Waits until each of `meddlers` has had its try, and then expects `document` to be the empty
/// page, loaded to its end.
fn assert_next_page_stays(test: &FrameTest, webview: &WebView, document: &str, meddlers: &[&str]) {
    let script = format!(
        "{document}.title === 'empty' && {document}.location.pathname === '/empty' && \
         {document}.readyState === 'complete'"
    );
    spin_for_at_most(&test.servo_test, Duration::from_secs(8), || {
        let received = test.beacons.lock().unwrap();
        !meddlers
            .iter()
            .all(|who| received.contains(&format!("{who}-meddled")))
    });
    assert!(comes_true(&test.servo_test, webview, &script));
    spin_for_at_most(&test.servo_test, Duration::from_millis(500), || true);
    assert!(comes_true(&test.servo_test, webview, &script));
    let received = test.beacons.lock().unwrap();
    for who in meddlers {
        assert!(received.contains(&format!("{who}-meddled")), "{received:?}");
    }
}

fn test_a_frame_cannot_take_the_next_page_in_one_process() {
    test_a_frame_cannot_take_the_next_page(false, "localhost");
}

fn test_a_frame_cannot_take_the_next_page_in_several_processes() {
    test_a_frame_cannot_take_the_next_page(true, "localhost");
}

fn test_a_frame_cannot_take_the_next_page_of_another_site_in_one_process() {
    test_a_frame_cannot_take_the_next_page(false, "127.0.0.1");
}

fn test_a_frame_cannot_take_the_next_page_of_another_site_in_several_processes() {
    test_a_frame_cannot_take_the_next_page(true, "127.0.0.1");
}

fn test_a_frame_cannot_take_the_next_page_of_its_frame_in_one_process() {
    test_a_frame_cannot_take_the_next_page_of_its_frame(false);
}

fn test_a_frame_cannot_take_the_next_page_of_its_frame_in_several_processes() {
    test_a_frame_cannot_take_the_next_page_of_its_frame(true);
}

fn test_frames_of_a_left_page_are_told_in_one_process() {
    test_frames_of_a_left_page_are_told(false);
}

fn test_frames_of_a_left_page_are_told_in_several_processes() {
    test_frames_of_a_left_page_are_told(true);
}

fn test_beforeunload_of_a_page_that_goes_on_in_one_process() {
    test_beforeunload_of_a_page_that_goes_on(false);
}

fn test_beforeunload_of_a_page_that_goes_on_in_several_processes() {
    test_beforeunload_of_a_page_that_goes_on(true);
}

fn test_the_last_handlers_run_on_quitting_in_one_process() {
    test_the_last_handlers_run_on_quitting(false);
}

fn test_the_last_handlers_run_on_quitting_in_several_processes() {
    test_the_last_handlers_run_on_quitting(true);
}

fn test_endless_last_handlers_do_not_hold_the_browser_open_in_one_process() {
    test_endless_last_handlers_do_not_hold_the_browser_open(false);
}

fn test_endless_last_handlers_do_not_hold_the_browser_open_in_several_processes() {
    test_endless_last_handlers_do_not_hold_the_browser_open(true);
}

fn test_a_stuck_last_handler_does_not_hold_the_browser_open_in_one_process() {
    test_a_stuck_last_handler_does_not_hold_the_browser_open(false);
}

fn test_a_stuck_last_handler_does_not_hold_the_browser_open_in_several_processes() {
    test_a_stuck_last_handler_does_not_hold_the_browser_open(true);
}

fn test_frames_in_a_frame_that_goes_on_are_told_in_one_process() {
    test_frames_in_a_frame_that_goes_on_are_told(false);
}

fn test_frames_in_a_frame_that_goes_on_are_told_in_several_processes() {
    test_frames_in_a_frame_that_goes_on_are_told(true);
}

fn test_frames_of_a_tab_closed_by_the_embedder_are_told_in_one_process() {
    test_frames_of_a_tab_closed_by_the_embedder_are_told(false);
}

fn test_frames_of_a_tab_closed_by_the_embedder_are_told_in_several_processes() {
    test_frames_of_a_tab_closed_by_the_embedder_are_told(true);
}

fn test_frames_of_a_tab_closed_by_the_page_are_told_in_one_process() {
    test_frames_of_a_tab_closed_by_the_page_are_told(false);
}

fn test_frames_of_a_tab_closed_by_the_page_are_told_in_several_processes() {
    test_frames_of_a_tab_closed_by_the_page_are_told(true);
}

/// Issue #991: a frame of another site that is still busy with its `pagehide` holds up neither
/// the page around it nor the next one.
fn test_a_frame_that_does_not_answer_holds_nothing_up(multiprocess: bool) {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = multiprocess;
        let mut preferences = servo::Preferences::default();
        preferences.network_proxy_mode = "none".into();
        builder.opts(opts).preferences(preferences)
    });
    let (_server, mut page, empty, beacons) = frame_tree();
    page.set_query(Some("who=top&hang"));
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(page)
        .build();
    wait_for_beacons(&servo_test, &beacons, &DOCUMENTS, &["pageshow-false"]);

    let start = Instant::now();
    webview.load(empty);
    assert!(wait_for_title(&servo_test, &webview, "empty"));
    spin_for_at_most(&servo_test, Duration::from_secs(10), || {
        !beacons.lock().unwrap().contains(&"top-hidden".to_owned())
    });
    assert!(beacons.lock().unwrap().contains(&"top-hidden".to_owned()));
    assert!(start.elapsed() < Duration::from_secs(10));
}

fn test_a_frame_that_does_not_answer_holds_nothing_up_in_one_process() {
    test_a_frame_that_does_not_answer_holds_nothing_up(false);
}

fn test_a_frame_that_does_not_answer_holds_nothing_up_in_several_processes() {
    test_a_frame_that_does_not_answer_holds_nothing_up(true);
}

/// A document that says what it is told by a synchronous request, which the server has had when
/// the handler goes on. With `loop` its last two handlers never end, with `open` it first opens
/// a tab that runs on its thread, and with `stuck` its `pagehide` asks a server that never
/// answers.
const GOODBYE: &str = r#"<!DOCTYPE html><title>goodbye</title><body><script>
const say = (what) => {
  for (let i = 0; i < 10000000; i++);
  const request = new XMLHttpRequest();
  request.open('GET', `/said/${what}`, false);
  request.send();
};
const asked = new URLSearchParams(location.search);
for (const what of ['beforeunload', 'pagehide', 'unload']) {
  addEventListener(what, () => {
    say(what);
    if (asked.has('loop') && what !== 'beforeunload') {
      for (;;) {}
    }
  });
}
if (asked.has('stuck')) {
  addEventListener('pagehide', () => {
    const request = new XMLHttpRequest();
    request.open('GET', asked.get('stuck'), false);
    request.send();
  });
}
if (asked.has('open')) {
  window.open('/empty');
}
</script>"#;

/// Takes the tabs that pages open.
struct Opened {
    rendering_context: Rc<dyn servo::RenderingContext>,
    tabs: RefCell<Vec<WebView>>,
}

impl WebViewDelegate for Opened {
    fn request_create_new(&self, parent: WebView, request: servo::CreateNewWebViewRequest) {
        let tab = request
            .builder(self.rendering_context.clone())
            .delegate(parent.delegate())
            .build();
        self.tabs.borrow_mut().push(tab);
    }
}

/// Loads [`GOODBYE`] with `query`, quits, and gives how long that took and what the server was
/// told until then.
fn quit_with_a_page(multiprocess: bool, query: &str) -> (Duration, Vec<String>) {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = multiprocess;
        let mut preferences = servo::Preferences::default();
        preferences.network_proxy_mode = "none".into();
        builder.opts(opts).preferences(preferences)
    });
    let said = Arc::new(Mutex::new(Vec::new()));
    let received = said.clone();
    let (_server, url) = make_server(
        move |request: HyperRequest<Incoming>,
              response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            let path = request.uri().path();
            if let Some(what) = path.strip_prefix("/said/") {
                received.lock().unwrap().push(what.to_owned());
            }
            let body = if path == "/empty" {
                "<!DOCTYPE html><title>empty</title>"
            } else {
                GOODBYE
            };
            response
                .headers_mut()
                .insert(CONTENT_TYPE, HeaderValue::from_static("text/html"));
            *response.body_mut() = make_body(body.as_bytes().to_vec());
        },
    );
    let mut page = url.url().into_url();
    page.set_query(Some(query));
    let opened = Rc::new(Opened {
        rendering_context: servo_test.rendering_context.clone(),
        tabs: Default::default(),
    });
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .delegate(opened.clone())
        .url(page)
        .build();
    assert!(wait_for_title(&servo_test, &webview, "goodbye"));
    if query.contains("open") {
        spin_for_at_most(&servo_test, Duration::from_secs(8), || {
            opened.tabs.borrow().is_empty()
        });
        assert!(wait_for_title(
            &servo_test,
            &opened.tabs.borrow()[0],
            "empty"
        ));
    }

    let start = Instant::now();
    let tabs = opened.tabs.take();
    drop(webview);
    drop(tabs);
    drop(servo_test);
    let took = start.elapsed();
    let said = said.lock().unwrap().clone();
    (took, said)
}

/// Issue #1140: the last handlers of a page run when the browser quits.
fn test_the_last_handlers_run_on_quitting(multiprocess: bool) {
    let (took, said) = quit_with_a_page(multiprocess, "");
    assert_eq!(said, ["beforeunload", "pagehide", "unload"]);
    assert!(took < Duration::from_secs(8), "{took:?}");
}

/// Issue #1140: handlers that never end are ended, one after the other, also where two tabs
/// share a script thread, which closing each of the tabs alone does not end.
fn test_endless_last_handlers_do_not_hold_the_browser_open(multiprocess: bool) {
    let (took, said) = quit_with_a_page(multiprocess, "loop&open");
    assert_eq!(said, ["beforeunload", "pagehide", "unload"]);
    assert!(took < Duration::from_secs(9), "{took:?}");
}

/// Issue #1140: a last handler that waits for a server, which no interrupt ends, is left behind.
fn test_a_stuck_last_handler_does_not_hold_the_browser_open(multiprocess: bool) {
    // Connections are taken by the system, and nothing ever answers.
    let silent = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = silent.local_addr().expect("an address").port();
    let (took, _) = quit_with_a_page(multiprocess, &format!("stuck=http://127.0.0.1:{port}/"));
    assert!(took >= Duration::from_secs(9), "not stuck: {took:?}");
    assert!(took < Duration::from_secs(20), "{took:?}");
}

/// A web font, and so one whose bytes WebRender holds and counts.
const AHEM: &[u8] = include_bytes!("../../../tests/wpt/tests/fonts/Ahem.ttf");

/// The rule that gives the family `name` to [`AHEM`]. `kind` is part of the font's address, so
/// that two rules with another `kind` name two fonts.
fn font_face(name: &str, kind: &str) -> String {
    let font = base64::engine::general_purpose::STANDARD.encode(AHEM);
    format!("@font-face {{ font-family: {name}; src: url(data:font/{kind};base64,{font}) }}")
}

/// A page whose title is `title` and whose text is in a web font.
fn page_with_a_web_font(title: &str) -> Url {
    let rule = font_face("first", "ttf");
    Url::parse(&format!(
        "data:text/html,<!DOCTYPE html><title>{title}</title><style>{rule}</style>\
         <body style='font: 32px first'>{title}</body>"
    ))
    .expect("The URL of the page should be valid")
}

/// The bytes that WebRender holds of `kind`: `fonts` or `images`.
fn webrender_bytes(servo_test: &ServoTest, kind: &str) -> usize {
    let report: Arc<Mutex<Option<MemoryReportResult>>> = Arc::default();
    let report_from_callback = report.clone();
    let callback = GenericCallback::new(move |result| {
        if let Ok(result) = result {
            *report_from_callback.lock().unwrap() = Some(result);
        }
    })
    .expect("Should be able to create a memory report callback");
    servo_test.servo().create_memory_report(callback);
    let waiting = report.clone();
    servo_test.spin(move || waiting.lock().unwrap().is_none());

    let result = report.lock().unwrap().take().expect("a memory report");
    result
        .results
        .iter()
        .flat_map(|process| process.reports.iter())
        .filter(|report| report.path == ["webrender", kind])
        .map(|report| report.size)
        .sum()
}

/// The bytes of the fonts that WebRender holds.
fn font_bytes(servo_test: &ServoTest) -> usize {
    webrender_bytes(servo_test, "fonts")
}

/// Wait until WebRender holds as many bytes of fonts as `wanted` accepts: a page tells of its
/// fonts, and takes them back, in its own time.
fn wait_for_font_bytes(servo_test: &ServoTest, what: &str, wanted: impl Fn(usize) -> bool) {
    let start = Instant::now();
    loop {
        let bytes = font_bytes(servo_test);
        if wanted(bytes) {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "{what}: WebRender holds {bytes} bytes of fonts"
        );
        spin_for_at_most(servo_test, Duration::from_millis(100), || true);
    }
}

/// Counts the times that the embedder is told that nothing is drawn any more.
#[derive(Default)]
struct DrawingStopped(Cell<usize>);

impl ServoDelegate for DrawingStopped {
    fn notify_error(&self, error: ServoError) {
        if matches!(error, ServoError::DrawingStopped) {
            self.0.set(self.0.get() + 1);
        }
    }
}

/// Issue #969: a web font is replaced, a tab goes to another page and tabs are closed. The
/// drawing goes on, and WebRender does not keep the fonts of what is gone.
fn test_fonts_of_pages_that_go(multiprocess: bool) {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = multiprocess;
        builder.opts(opts)
    });
    let stopped = Rc::new(DrawingStopped::default());
    servo_test.servo().set_delegate(stopped.clone());
    let open = |url: Url, title: &str| {
        let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
            .url(url)
            .delegate(Rc::new(WebViewDelegateImpl::default()))
            .build();
        assert!(wait_for_title(&servo_test, &webview, title));
        webview
    };

    // A tab that stays: WebRender is not started anew for the tabs that follow.
    let staying = open(page("staying"), "staying");
    wait_for_webview_scene_to_be_up_to_date(&servo_test, &staying);
    let before = font_bytes(&servo_test);
    let one_more = |bytes: usize| bytes >= before + AHEM.len() && bytes < before + 2 * AHEM.len();

    let tab = open(page_with_a_web_font("replaced"), "replaced");
    wait_for_font_bytes(&servo_test, "a page with a web font", one_more);
    wait_for_webview_scene_to_be_up_to_date(&servo_test, &tab);

    // The web font is replaced by another one.
    let rule = font_face("second", "otf");
    let replace = format!(
        "document.querySelector('style').textContent = '{rule}'; \
         document.body.style.fontFamily = 'second';"
    );
    evaluate_javascript(&servo_test, tab.clone(), replace).expect("the font is replaced");
    evaluate_javascript(&servo_test, tab.clone(), "document.body.offsetWidth")
        .expect("the page is laid out");
    wait_for_webview_scene_to_be_up_to_date(&servo_test, &tab);
    wait_for_font_bytes(&servo_test, "the web font was replaced", one_more);

    // The tab goes to another page. The one it leaves may be kept for the way back.
    tab.load(page("elsewhere"));
    assert!(wait_for_title(&servo_test, &tab, "elsewhere"));
    wait_for_webview_scene_to_be_up_to_date(&servo_test, &tab);
    drop(tab);
    wait_for_font_bytes(&servo_test, "the tab was closed", |bytes| bytes <= before);
    wait_for_webview_scene_to_be_up_to_date(&servo_test, &staying);

    for round in 0..5 {
        let title = format!("page {round}");
        let tab = open(page_with_a_web_font(&title), &title);
        wait_for_font_bytes(&servo_test, &title, one_more);
        wait_for_webview_scene_to_be_up_to_date(&servo_test, &tab);
        drop(tab);
        wait_for_font_bytes(&servo_test, &title, |bytes| bytes <= before);
        wait_for_webview_scene_to_be_up_to_date(&servo_test, &staying);
    }
    assert_eq!(stopped.0.get(), 0, "the drawing stopped");
}

fn test_fonts_of_pages_that_go_in_one_process() {
    test_fonts_of_pages_that_go(false);
}

fn test_fonts_of_pages_that_go_in_several_processes() {
    test_fonts_of_pages_that_go(true);
}

/// The steps of the constellation that a test has seen so far (`preck_broker::trail`).
#[derive(Default)]
struct Trail(RefCell<Vec<Told>>);

impl Trail {
    /// Take in the steps since the last call.
    fn read(&self) {
        self.0.borrow_mut().extend(trail::take());
    }

    /// Forget the steps so far: what comes next is about another navigation.
    fn begin(&self) {
        self.read();
        self.0.borrow_mut().clear();
    }

    /// Where `step` of `page` is, the first time.
    fn place(&self, page: PipelineId, step: Step) -> Option<usize> {
        self.0
            .borrow()
            .iter()
            .position(|told| told.pipeline == page && told.step == step)
    }

    /// That `page` had both steps, and the first one first.
    fn assert_order(&self, first: (PipelineId, Step), then: (PipelineId, Step)) {
        let places = (self.place(first.0, first.1), self.place(then.0, then.1));
        assert!(
            matches!(places, (Some(first), Some(then)) if first < then),
            "{first:?} should come before {then:?}: {:#?}",
            self.0.borrow()
        );
    }

    /// Every page that was woken could show itself in its tab at that moment, and one at the top
    /// could set the tab's title.
    fn assert_pages_wake_in_their_tab(&self) {
        for told in self.0.borrow().iter() {
            if told.step != Step::Woken {
                continue;
            }
            assert_eq!(told.shown, Shown::Now, "{told:?}");
            assert!(
                told.speaks_for_the_top || told.is_frame != Some(false),
                "{told:?}"
            );
        }
    }

    /// The pages for which `is_asked` holds of some step, in the order of those steps.
    fn pages(&self, is_asked: impl Fn(&Told) -> bool) -> Vec<PipelineId> {
        let mut pages = Vec::new();
        for told in self.0.borrow().iter().filter(|told| is_asked(told)) {
            if !pages.contains(&told.pipeline) {
                pages.push(told.pipeline);
            }
        }
        pages
    }
}

/// Issue #802: the constellation tells the records of the content processes what each tab shows
/// before a page can act on it: for a navigation to another site, a frame that is made in a page
/// while it is left, Back, a frame that is removed and a process that is lost.
///
/// The checks 26, 42 and 44 of `docs/design/process-broker.md` go by what the records were told.
fn test_records_are_told_what_a_tab_shows() {
    let list = PathBuf::from(
        std::env::var(CONTENT_PROCESS_LIST_VARIABLE)
            .expect("The test program should have been started with a list of content processes"),
    );
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = true;
        opts.hard_fail = false;
        builder.opts(opts)
    });
    let (_server, url) = make_server(
        |request: HyperRequest<Incoming>,
         response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            let port = request
                .headers()
                .get("host")
                .and_then(|host| host.to_str().ok())
                .and_then(|host| host.rsplit(':').next())
                .unwrap_or_default()
                .to_owned();
            let body = match request.uri().path() {
                "/first" => format!(
                    "<!DOCTYPE html><title>first</title>\
                     <iframe id=frame src='http://127.0.0.1:{port}/frame'></iframe>\
                     <script>addEventListener('pagehide', () => {{\
                       document.body.append(document.createElement('iframe'));\
                       const late = document.createElement('iframe');\
                       late.src = 'http://127.0.0.1:{port}/late';\
                       document.body.append(late);\
                     }});</script>"
                ),
                "/second" => "<!DOCTYPE html><title>second</title>second".to_owned(),
                "/lost" => "<!DOCTYPE html><title>lost</title>lost".to_owned(),
                _ => "<!DOCTYPE html><p>a frame</p>".to_owned(),
            };
            response.headers_mut().insert(
                CONTENT_TYPE,
                HeaderValue::from_static("text/html; charset=utf-8"),
            );
            *response.body_mut() = make_body(body.into_bytes());
        },
    );
    // Three sites, so three content processes for one tab.
    let on = |host: &str, path: &str| {
        let mut url = url.url().into_url();
        url.set_host(Some(host)).expect("a host");
        url.set_path(path);
        url
    };
    // The test runner ends a test after 20 seconds and shows only what it wrote until then. So the
    // waits end before that, and each step is written down.
    let limit = Duration::from_secs(12);
    servo_test.set_deadline(Duration::from_secs(16));
    let begun = Instant::now();
    let step = |what: &str| eprintln!("after {:?}: {what}", begun.elapsed());
    let trail = Trail::default();
    trail::keep();

    // The first page, with a frame of another site.
    step("the first page");
    let delegate = Rc::new(WebViewDelegateImpl::default());
    let tab = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(on("localhost", "/first"))
        .delegate(delegate.clone())
        .build();
    let shows = |title: &str| {
        !spin_for_at_most(&servo_test, limit, || {
            tab.page_title().as_deref() != Some(title) || tab.load_status() != LoadStatus::Complete
        })
    };
    assert!(shows("first"), "the first page did not load");
    trail.read();
    let [first] = trail.pages(|told| told.step == Step::MadeActive)[..] else {
        panic!("one page should have become the tab's: {:#?}", trail.0);
    };
    let process_of = |page: PipelineId| {
        let steps = trail.0.borrow();
        let held = steps.iter().find(|told| told.pipeline == page);
        held.expect("a step of the page").process.clone()
    };
    let first_process = process_of(first);
    let [frame] = trail.pages(|told| {
        told.step == Step::SentToProcess &&
            told.is_frame == Some(true) &&
            told.process != first_process
    })[..] else {
        panic!("one frame of another site should be there: {:#?}", trail.0);
    };
    for told in trail.0.borrow().iter() {
        if told.step == Step::SentToProcess {
            assert_eq!(told.shown, Shown::Now, "{told:?}");
        }
    }
    trail.assert_pages_wake_in_their_tab();

    // A navigation to a page of another site. The first page makes a frame while it is left.
    step("the second page");
    trail.begin();
    tab.load(on("127.0.0.2", "/second"));
    assert!(shows("second"), "the second page did not load");
    let late_frames = || {
        trail.read();
        trail.pages(|told| told.step == Step::SentToProcess && told.shown == Shown::MadeOutOfTab)
    };
    step("the frames that are made late");
    spin_for_at_most(&servo_test, limit, || late_frames().is_empty());
    let [late] = late_frames()[..] else {
        panic!("the frame that was made late: {:#?}", trail.0);
    };
    let [second] = trail.pages(|told| told.step == Step::MadeActive)[..] else {
        panic!("one page should have become the tab's: {:#?}", trail.0);
    };
    assert_ne!(process_of(second), first_process);
    for left in [first, frame] {
        trail.assert_order((left, Step::LeftTab), (second, Step::Woken));
        trail.assert_order((left, Step::LeftTab), (second, Step::MadeActive));
    }
    trail.assert_pages_wake_in_their_tab();
    for told in trail.0.borrow().iter() {
        if told.pipeline == first && told.step == Step::LeftTab {
            assert_eq!(told.shown, Shown::Lately);
            assert!(!told.speaks_for_the_top);
        }
    }

    // The page also made a frame without an address, before the late one (which began as such a
    // frame too). Its document was there at once, and has to hear that it is not in the tab: only
    // then does it draw itself anew when it is woken.
    let empty_frames = trail.pages(|told| {
        told.step == Step::Held &&
            told.shown == Shown::MadeOutOfTab &&
            told.process == first_process
    });
    let [empty, _] = empty_frames[..] else {
        panic!("the two frames in the first process: {:#?}", trail.0);
    };
    trail.assert_order((empty, Step::Held), (empty, Step::ToldNotActive));
    assert!(trail.place(empty, Step::Woken).is_none());

    // Back: the first page and its frames are alive, and are shown before they are woken. The page
    // says its title as it wakes, and the tab has it.
    step("back");
    trail.begin();
    tab.go_back(1);
    assert!(
        !spin_for_at_most(&servo_test, limit, || {
            trail.read();
            tab.page_title().as_deref() != Some("first") ||
                trail.place(first, Step::MadeActive).is_none()
        }),
        "the tab should have the title of the page that it went back to: {:#?}",
        trail.0
    );
    trail.assert_order((second, Step::LeftTab), (first, Step::Woken));
    trail.assert_order((second, Step::LeftTab), (first, Step::MadeActive));
    for shown in [first, frame, empty] {
        trail.assert_order((shown, Step::EnteredTab), (shown, Step::Woken));
    }
    assert!(trail.place(late, Step::EnteredTab).is_some());
    trail.assert_pages_wake_in_their_tab();

    // The page removes the frame: it leaves the tab without waiting for its process.
    step("the frame is removed");
    trail.begin();
    let result = evaluate_javascript(
        &servo_test,
        tab.clone(),
        "document.getElementById('frame').remove(); 1",
    );
    assert_eq!(result, Ok(JSValue::Number(1.0)));
    spin_for_at_most(&servo_test, limit, || {
        trail.read();
        trail.place(frame, Step::Released).is_none()
    });
    trail.assert_order((frame, Step::LeftTab), (frame, Step::Released));
    assert!(trail.place(first, Step::LeftTab).is_none());

    // A process that is lost: its page leaves the tab, and then the page in its place comes.
    step("a page whose process will be lost");
    trail.begin();
    let before = content_processes(&list);
    let delegate_of_lost = Rc::new(WebViewDelegateImpl::default());
    let lost_tab = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(on("localhost", "/lost"))
        .delegate(delegate_of_lost.clone())
        .build();
    spin_for_at_most(&servo_test, limit, || {
        lost_tab.page_title().as_deref() != Some("lost") ||
            lost_tab.load_status() != LoadStatus::Complete
    });
    trail.read();
    let [lost] = trail.pages(|told| told.step == Step::MadeActive)[..] else {
        panic!("one page should have become the tab's: {:#?}", trail.0);
    };
    let after = content_processes(&list);
    let new: Vec<&u32> = after.iter().filter(|pid| !before.contains(pid)).collect();
    let [process] = new[..] else {
        panic!("the page should have a process of its own: {before:?} then {after:?}");
    };
    trail.begin();
    step("its process is lost");
    kill(*process);
    let next = || {
        trail.read();
        trail.pages(|told| told.step == Step::MadeActive)
    };
    spin_for_at_most(&servo_test, limit, || {
        delegate_of_lost.crashes.get() == 0 || next().is_empty()
    });
    let [in_its_place] = next()[..] else {
        panic!(
            "a page should have taken the place of the lost one: {:#?}",
            trail.0
        );
    };
    trail.assert_order((lost, Step::LeftTab), (in_its_place, Step::Woken));
    trail.assert_order((lost, Step::LeftTab), (in_its_place, Step::MadeActive));
    trail.assert_pages_wake_in_their_tab();

    // Nothing that these pages did was refused, also while they were left.
    assert_eq!(trail::refusals(), Vec::<String>::new());
    assert_eq!(delegate.crashes.get(), 0);
    step("all is as it should be, and the engine shuts down");
}

/// Two canvases beside each other, and `show`, which gives each of them an `ImageBitmap`: one of a
/// colour, an empty one, or none (`null`). The title is the step's name when that is done.
const BITMAPRENDERER_PAGE: &str = "data:text/html,<!DOCTYPE html><title>loading</title>\
    <style>canvas { position: absolute; top: 0; width: 100px; height: 100px }</style>\
    <canvas id=first style='left: 0'></canvas><canvas id=second style='left: 100px'></canvas>\
    <script>\
    async function bitmap(kind) {\
        if (kind === null) { return null; }\
        const source = document.createElement('canvas');\
        source.width = source.height = 10;\
        if (kind === 'empty') {\
            const empty = await createImageBitmap(source, 20, 0, 1000, 1, { resizeWidth: 1 });\
            if (empty.width * empty.height !== 0) { throw 'the bitmap is not empty'; }\
            return empty;\
        }\
        const context = source.getContext('2d');\
        context.fillStyle = kind;\
        context.fillRect(0, 0, 10, 10);\
        return createImageBitmap(source);\
    }\
    async function show(step, first, second) {\
        try {\
            const bitmaps = [await bitmap(first), await bitmap(second)];\
            ['first', 'second'].forEach((id, index) => {\
                const context = document.getElementById(id).getContext('bitmaprenderer');\
                context.transferFromImageBitmap(bitmaps[index]);\
            });\
            document.title = step;\
        } catch (error) { document.title = 'error: ' + error; }\
    }\
    </script>";

/// Issue #1086: a `bitmaprenderer` canvas shows nothing after an empty `ImageBitmap`, whether it
/// had an image before or not, and shows the next one that is not empty.
fn test_bitmaprenderer_after_an_empty_bitmap(multiprocess: bool) {
    const NOTHING: [u8; 4] = [255, 255, 255, 255];
    const RED: [u8; 4] = [255, 0, 0, 255];
    const LIME: [u8; 4] = [0, 255, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];

    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = multiprocess;
        builder.opts(opts)
    });
    let start = Instant::now();
    servo_test.set_deadline(Duration::from_secs(16));

    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(Url::parse(BITMAPRENDERER_PAGE).expect("The URL of the page should be valid"))
        .delegate(Rc::new(WebViewDelegateImpl::default()))
        .build();

    // The colours in the middle of the two canvases.
    let picture = || {
        let colours = Rc::new(Cell::new(None));
        webview.take_screenshot(None, {
            let colours = colours.clone();
            move |result| {
                let image = result.expect("A picture of the page should be taken");
                colours.set(Some([50, 150].map(|x| image.get_pixel(x, 50).0)));
            }
        });
        servo_test.spin_for(
            || "a picture of the page".to_owned(),
            || colours.get().is_none(),
        );
        colours.get().expect("Should have waited for the picture")
    };

    for (step, first, second, wanted) in [
        ("one", "'red'", "'empty'", [RED, NOTHING]),
        ("two", "'empty'", "'lime'", [NOTHING, LIME]),
        ("three", "'blue'", "null", [BLUE, NOTHING]),
        ("four", "'lime'", "'red'", [LIME, RED]),
    ] {
        let script = format!("show('{step}', {first}, {second}); 0");
        let result = evaluate_javascript(&servo_test, webview.clone(), script);
        assert_eq!(result, Ok(JSValue::Number(0.0)));
        assert!(
            wait_for_title(&servo_test, &webview, step),
            "Step {step}: the page could not give the canvases their bitmaps: {:?}",
            webview.page_title()
        );
        loop {
            let shown = picture();
            if shown == wanted {
                break;
            }
            assert!(
                start.elapsed() < Duration::from_secs(12),
                "Step {step}: the canvases show {shown:?}, not {wanted:?}"
            );
        }
    }
}

fn test_bitmaprenderer_after_an_empty_bitmap_in_one_process() {
    test_bitmaprenderer_after_an_empty_bitmap(false);
}

const BITMAPRENDERER_IN_SEVERAL_PROCESSES: &str =
    "test_bitmaprenderer_after_an_empty_bitmap_in_several_processes";

/// Set in the program that [`no_image_is_refused`] starts.
const REFUSALS_ARE_READ_VARIABLE: &str = "SERVO_TEST_REFUSALS_ARE_READ";

/// The same with the process split, and the first process refuses none of the page's images. It
/// writes a refusal to standard error, so the test runs in a program of its own whose standard
/// error is a file that is read afterwards.
fn test_bitmaprenderer_after_an_empty_bitmap_in_several_processes() {
    no_image_is_refused(BITMAPRENDERER_IN_SEVERAL_PROCESSES, || {
        test_bitmaprenderer_after_an_empty_bitmap(true)
    });
}

/// Run `test`, whose name is `name`, in a program of its own, and fail if the first process
/// refused an image in it.
fn no_image_is_refused(name: &str, test: fn()) {
    if std::env::var_os(REFUSALS_ARE_READ_VARIABLE).is_some() {
        return test();
    }

    let mut errors = tempfile::NamedTempFile::new().expect("A file for the standard error");
    let program = std::env::current_exe().expect("The test program should know its path");
    let status = Command::new(program)
        .arg(name)
        .env(REFUSALS_ARE_READ_VARIABLE, "1")
        .stderr(errors.reopen().expect("The file should open again"))
        .status()
        .expect("The test program should be able to start itself");
    let mut written = Vec::new();
    errors
        .read_to_end(&mut written)
        .expect("The standard error should be readable");
    let written = String::from_utf8_lossy(&written);
    eprintln!("{written}");
    assert!(status.success(), "The test failed: {status}");
    assert!(
        !written.contains("refused paint::UpdateImages"),
        "An image of an honest page was refused"
    );
}

/// How many canvases each step of [`test_bitmaprenderer_canvases_that_go`] makes.
const CANVASES: usize = 100;

/// `fill` gives each canvas a new size and a picture of that size, `make` makes such canvases in a
/// document, and `run` does some work and then makes the step's name the title.
const CANVASES_PAGE: &str = "data:text/html,<!DOCTYPE html><title>canvases</title><body><script>\
    async function fill(canvases, size) {\
        for (const canvas of canvases) {\
            canvas.width = canvas.height = size;\
            const bitmap = await createImageBitmap(new ImageData(size, size));\
            canvas.getContext('bitmaprenderer').transferFromImageBitmap(bitmap);\
        }\
    }\
    async function make(owner, count, size) {\
        const canvases = Array.from({ length: count }, () => owner.createElement('canvas'));\
        await fill(canvases, size);\
        return canvases;\
    }\
    async function run(step, work) {\
        try { await work(); document.title = step; }\
        catch (error) { document.title = 'error: ' + error; }\
    }\
    </script></body>";

/// Issue #1128: WebRender keeps one picture for each `bitmaprenderer` canvas, and none of a canvas
/// that was collected or whose page has ended.
fn test_bitmaprenderer_canvases_that_go(multiprocess: bool) {
    const LARGE: usize = 100 * 100 * 4;
    const SMALL: usize = 50 * 50 * 4;

    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = multiprocess;
        let mut preferences = servo::Preferences::default();
        preferences.dom_testutils_enabled = true;
        builder.opts(opts).preferences(preferences)
    });
    let open = |url: Url, title: &str| {
        let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
            .url(url)
            .delegate(Rc::new(WebViewDelegateImpl::default()))
            .build();
        assert!(wait_for_title(&servo_test, &webview, title));
        webview
    };
    // Wait until the pictures take as many bytes as `wanted` accepts.
    let wait = |step: &str, wanted: &dyn Fn(usize) -> bool| {
        let start = Instant::now();
        loop {
            let bytes = webrender_bytes(&servo_test, "images");
            if wanted(bytes) {
                eprintln!("{step}: WebRender holds {bytes} bytes of images");
                return;
            }
            assert!(
                start.elapsed() < Duration::from_secs(8),
                "{step}: WebRender holds {bytes} bytes of images, which is wrong"
            );
            spin_for_at_most(&servo_test, Duration::from_millis(100), || true);
        }
    };

    // A tab that stays: WebRender does not end with the other one.
    let staying = open(page("staying"), "staying");
    wait_for_webview_scene_to_be_up_to_date(&servo_test, &staying);
    let before = webrender_bytes(&servo_test, "images");
    // One picture of `size` bytes for each canvas. The allocator may round a size up.
    let one_for_each = |bytes: usize, size: usize| {
        let pictures = CANVASES * size;
        bytes >= before + pictures && bytes < before + pictures + pictures / 4
    };

    let url = Url::parse(CANVASES_PAGE).expect("The URL of the page should be valid");
    let tab = open(url, "canvases");
    let script = |script: &str| {
        let result = evaluate_javascript(&servo_test, tab.clone(), format!("{script}; 0"));
        assert_eq!(result, Ok(JSValue::Number(0.0)));
    };
    let run = |step: &str, work: &str| {
        script(&format!("run('{step}', async () => {{ {work} }})"));
        assert!(
            wait_for_title(&servo_test, &tab, step),
            "{step}: the title is {:?}",
            tab.page_title()
        );
    };
    let make = format!("window.made = await make(document, {CANVASES}, 100)");

    run("made", &make);
    wait("made", &|bytes| one_for_each(bytes, LARGE));

    // Another size: the new picture takes the place of the old one.
    run("smaller", "await fill(made, 50)");
    wait("smaller", &|bytes| one_for_each(bytes, SMALL));

    // All but one are let go. The collector may take a number on the stack for the address of a
    // canvas, so a few may stay for a while.
    let few_are_left = |bytes: usize| {
        script("TestUtils.gc()");
        bytes < before + CANVASES * SMALL / 10
    };
    script("made.length = 1");
    let one_is_left = |bytes: usize| few_are_left(bytes) && bytes >= before + SMALL;
    wait("let go", &one_is_left);

    // The canvases of a frame, whose page ends while the page around it stays.
    let frame = format!(
        "made.length = 0; \
         const frame = document.createElement('iframe'); \
         frame.srcdoc = 'a frame'; \
         const loaded = new Promise(resolve => frame.onload = resolve); \
         document.body.append(frame); \
         await loaded; \
         frame.contentWindow.made = await make(frame.contentDocument, {CANVASES}, 100)"
    );
    run("in a frame", &frame);
    wait("in a frame", &|bytes| bytes >= before + CANVASES * LARGE);
    script("document.querySelector('iframe').remove()");
    wait("the frame was removed", &few_are_left);

    // The tab is closed. The test asks for no collection here.
    run("made again", &make);
    wait("made again", &|bytes| bytes >= before + CANVASES * LARGE);
    drop(tab);
    wait("the tab was closed", &|bytes| bytes <= before);
}

fn test_bitmaprenderer_canvases_that_go_in_one_process() {
    test_bitmaprenderer_canvases_that_go(false);
}

const CANVASES_THAT_GO_IN_SEVERAL_PROCESSES: &str =
    "test_bitmaprenderer_canvases_that_go_in_several_processes";

/// The same with the process split, and the first process refuses none of the page's messages
/// about its images, the last ones of a process that ends included.
fn test_bitmaprenderer_canvases_that_go_in_several_processes() {
    no_image_is_refused(CANVASES_THAT_GO_IN_SEVERAL_PROCESSES, || {
        test_bitmaprenderer_canvases_that_go(true)
    });
}

/// What a content process does first: write its process id into the list that the test program
/// that started it keeps, so that the test can tell which process is which.
fn write_down_content_process() {
    if let Some(list) = std::env::var_os(CONTENT_PROCESS_LIST_VARIABLE) {
        std::fs::write(Path::new(&list).join(std::process::id().to_string()), "")
            .expect("A content process should be able to write down its process id");
    }
}

fn main() {
    let mut token = None;
    let mut take_next = false;
    for arg in std::env::args() {
        if take_next {
            token = Some(arg);
            break;
        }
        if arg == "--content-process" {
            take_next = true;
        }
    }

    if let Some(token) = token {
        write_down_content_process();
        return run_content_process(token, ContentProcessParameters::default());
    }

    // See nextest custom test harness requirements:
    // <https://nexte.st/docs/design/custom-test-harnesses/>
    let args = std::env::args().collect::<Vec<_>>();

    // If there are no ignored tests or if the test harness doesn't support ignored tests,
    // the output MUST be empty
    if args.contains(&String::from("--ignored")) {
        return;
    }

    // Expected output:
    // ```
    // my-test-1: test
    // my-test-2: test
    // ```
    if args.contains(&String::from("--list")) {
        for (name, _) in TESTS {
            println!("{name}: test");
        }
        return;
    }

    let Some((_, test)) = TESTS
        .iter()
        .find(|(name, _)| args.iter().skip(1).any(|arg| arg == name))
    else {
        // No test is named: run each in a program of its own.
        let program = std::env::current_exe().expect("The test program should know its path");
        for (name, _) in TESTS {
            let status = Command::new(&program)
                .arg(name)
                .status()
                .expect("The test program should be able to start itself");
            if !status.success() {
                std::process::exit(status.code().unwrap_or(1));
            }
        }
        return;
    };

    // The content processes of the test write their process ids into a directory of the test's.
    let list = tempfile::tempdir().expect("A directory for the list of content processes");
    // SAFETY: nothing else is running yet: Servo has not been started, and this is the only
    // thread of the program.
    unsafe { std::env::set_var(CONTENT_PROCESS_LIST_VARIABLE, list.path()) };
    test();
}
