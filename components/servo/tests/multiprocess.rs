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

use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::time::{Duration, Instant};

use common::{ServoTest, WebViewDelegateImpl, evaluate_javascript};
use servo::{ContentProcessParameters, JSValue, WebViewBuilder, run_content_process};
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
