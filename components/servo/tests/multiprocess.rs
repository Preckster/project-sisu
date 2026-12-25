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
//!
//! Each test, or group of tests, has a file of its own in `multiprocess/`, with its own imports
//! and its own `tests!` line. A new file adds one line below, in its place by name; a new test in
//! a file that is there adds none. What several files use is in this file.

/// The tests of one file, by the name `nextest` gives them.
struct Tests(&'static [(&'static str, fn())]);

inventory::collect!(Tests);

/// Names the tests of a file to this program.
macro_rules! tests {
    ($($(#[$attribute:meta])* $test:ident),+ $(,)?) => {
        inventory::submit! {
            crate::Tests(&[$($(#[$attribute])* (stringify!($test), $test)),+])
        }
    };
}

mod common;

/// The files of the tests. `etc/ci/check_multiprocess_tests.py` (the Style check) fails for a
/// file that is not named here, and for a test that its file does not name in `tests!`.
mod multiprocess {
    pub(crate) mod back_over_pushed_state;
    pub(crate) mod back_while_loading;
    pub(crate) mod bitmaprenderer;
    pub(crate) mod blob_slices;
    pub(crate) mod blob_slices_collected;
    pub(crate) mod bluetooth_channel;
    pub(crate) mod broken_off_answers;
    pub(crate) mod cancelled_frame_load;
    pub(crate) mod ends_with_last_page;
    pub(crate) mod escaped_windows;
    pub(crate) mod file_bodies;
    pub(crate) mod file_dates;
    pub(crate) mod font_record;
    pub(crate) mod fonts_that_go;
    pub(crate) mod form_resubmission;
    pub(crate) mod frame_navigations;
    pub(crate) mod frame_src_without_page;
    pub(crate) mod frame_stop_reload;
    pub(crate) mod history_fragment_state;
    pub(crate) mod history_of_replaced_page;
    pub(crate) mod history_replace_fragment;
    pub(crate) mod history_replace_state;
    pub(crate) mod images_of_its_own;
    pub(crate) mod indexeddb_stored_values;
    pub(crate) mod large_glyphs;
    pub(crate) mod left_frame_of_another_site;
    pub(crate) mod left_page_beforeunload;
    pub(crate) mod left_page_frames;
    pub(crate) mod link_headers;
    pub(crate) mod link_in_new_tab;
    pub(crate) mod link_upgrade;
    pub(crate) mod load_without_page;
    pub(crate) mod loaded_again;
    pub(crate) mod lost_pages;
    pub(crate) mod many_workers;
    pub(crate) mod media_process;
    pub(crate) mod no_cors_body;
    pub(crate) mod no_cors_delete;
    pub(crate) mod notify_crashed;
    pub(crate) mod opened_documents;
    pub(crate) mod opened_local_files;
    pub(crate) mod page_zoom;
    pub(crate) mod port_messages;
    pub(crate) mod port_messages_kept;
    pub(crate) mod preference_observer;
    pub(crate) mod process_end;
    pub(crate) mod quit_handlers;
    pub(crate) mod redirect_to_another_site;
    pub(crate) mod reload_after_crash;
    pub(crate) mod reload_on_crash_news;
    pub(crate) mod sandboxing_flags;
    pub(crate) mod script_at_a_lost_process;
    pub(crate) mod scroll_after_back;
    pub(crate) mod shown_in_tab;
    pub(crate) mod stalled_uploads;
    pub(crate) mod text_of_its_own;
    pub(crate) mod typed_address;
    pub(crate) mod unanswered_script;
    pub(crate) mod unbuilt_gates;
    pub(crate) mod unopenable_link;
    pub(crate) mod web_fonts;
    pub(crate) mod webdriver_file_upload;
    pub(crate) mod webrtc_proxy;
}

use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use servo::profile_traits::mem::MemoryReportResult;
use servo::{ContentProcessParameters, JSValue, run_content_process};
use servo_base::generic_channel::GenericCallback;
use url::Url;

use crate::common::{ServoTest, evaluate_javascript};

/// The name of the environment variable that tells a content process where to write down its
/// process id. The content processes of a test are this program again, and they inherit it.
const CONTENT_PROCESS_LIST_VARIABLE: &str = "SERVO_TEST_CONTENT_PROCESS_LIST";

/// With a file of this name in the list of content processes, a content process reports its panics
/// to the constellation through its log, as `servoshell`'s content processes do. (A content
/// process is given only the environment variables on a written list, so it is told by a file.)
const LOG_PANICS_FILE: &str = "log-panics";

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

/// The bytes that WebRender holds of `kind`: `fonts` or `images`.
fn webrender_bytes(servo_test: &ServoTest, kind: &str) -> usize {
    reported_bytes(servo_test, ["webrender", kind])
}

/// The bytes that the memory reports name under `path`.
fn reported_bytes(servo_test: &ServoTest, path: [&str; 2]) -> usize {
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
        .filter(|report| report.path == path)
        .map(|report| report.size)
        .sum()
}

/// What a content process does first: write its process id into the list that the test program
/// that started it keeps, so that the test can tell which process is which.
fn write_down_content_process() {
    if let Some(list) = std::env::var_os(CONTENT_PROCESS_LIST_VARIABLE) {
        std::fs::write(Path::new(&list).join(std::process::id().to_string()), "")
            .expect("A content process should be able to write down its process id");
    }
}

/// All tests of all files, in the order of their names.
fn tests() -> Vec<(&'static str, fn())> {
    let mut tests: Vec<_> = inventory::iter::<Tests>
        .into_iter()
        .flat_map(|file| file.0.iter().copied())
        .collect();
    tests.sort_by_key(|(name, _)| *name);
    assert!(
        tests.windows(2).all(|pair| pair[0].0 != pair[1].0),
        "Two tests have the same name"
    );
    tests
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
        let logs_panics = std::env::var_os(CONTENT_PROCESS_LIST_VARIABLE)
            .is_some_and(|list| Path::new(&list).join(LOG_PANICS_FILE).exists());
        if logs_panics {
            std::panic::set_hook(Box::new(|info| {
                log::error!("{info}");
                // The report goes before the news that the process has ended.
                std::thread::sleep(Duration::from_millis(500));
            }));
        }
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
    let tests = tests();
    if args.contains(&String::from("--list")) {
        for (name, _) in &tests {
            println!("{name}: test");
        }
        return;
    }

    let Some((_, test)) = tests
        .iter()
        .find(|(name, _)| args.iter().skip(1).any(|arg| arg == name))
    else {
        // No test is named: run each in a program of its own.
        let program = std::env::current_exe().expect("The test program should know its path");
        for (name, _) in &tests {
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
