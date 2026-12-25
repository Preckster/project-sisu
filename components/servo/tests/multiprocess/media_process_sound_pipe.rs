// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The pipes that carry the sound of media processes (issue #1336): one for each page, which the
//! first process stops reading with the media process.

#![cfg(all(target_os = "linux", feature = "media-gstreamer"))]

use std::cell::RefCell;
use std::fs::OpenOptions;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use servo::{CreateNewWebViewRequest, WebView, WebViewBuilder, WebViewDelegate};

use super::media_process::{MediaPage, descriptors, media_page, media_page_with, samples_of};
use crate::common::{ServoTest, evaluate_javascript};
use crate::{comes_true, content_processes, kill, spin_for_at_most, wait_for_title};

tests![
    test_media_process_sound_ends_while_the_pipe_is_held,
    test_media_process_sound_of_one_page_is_muted_alone,
];

/// A media process that was taken over can pass the writing end of its pipe on, so that the pipe
/// does not end with it. The first process stops reading all the same.
fn test_media_process_sound_ends_while_the_pipe_is_held() {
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
    assert!(comes_true(&servo_test, &webview, "video.currentTime > 0"));
    let media = *content_processes(&list)
        .iter()
        .find(|process| !before.contains(process))
        .expect("A media process should have been started");
    let (number, pipe, _) = descriptors(media)
        .into_iter()
        .find(|(number, target, _)| *number > 2 && target.to_string_lossy().starts_with("pipe:"))
        .expect("The media process should have a pipe");
    // The other holder of the writing end.
    let _held = OpenOptions::new()
        .write(true)
        .open(format!("/proc/{media}/fd/{number}"))
        .expect("The pipe should open");
    let read_ends = || {
        descriptors(std::process::id())
            .iter()
            .filter(|(_, target, access)| *target == pipe && *access == libc::O_RDONLY)
            .count()
    };
    assert_eq!(read_ends(), 1);

    kill(media);
    spin_for_at_most(&servo_test, Duration::from_secs(5), || read_ends() > 0);
    assert_eq!(read_ends(), 0, "The first process still reads the pipe");
    server.close();
}

/// Keeps the page that the first one opens.
struct Opener {
    servo_test_context: Rc<dyn servo::RenderingContext>,
    opened: RefCell<Option<WebView>>,
}

impl WebViewDelegate for Opener {
    fn notify_new_frame_ready(&self, webview: WebView) {
        webview.paint();
    }

    fn request_create_new(&self, parent_webview: WebView, request: CreateNewWebViewRequest) {
        let webview = request
            .builder(self.servo_test_context.clone())
            .delegate(parent_webview.delegate())
            .build();
        self.opened.borrow_mut().replace(webview);
    }
}

/// The samples of `file` from `start` on that are not silence.
fn loud(file: &Path, start: usize) -> usize {
    samples_of(file)[start..]
        .iter()
        .filter(|sample| sample.abs() > 0.001)
        .count()
}

/// Waits until the clip that `script` started has ended.
fn ends(servo_test: &ServoTest, webview: &WebView, seconds: &str) {
    assert!(
        comes_true(servo_test, webview, &format!("{seconds} > 0")),
        "The clip should play to its end"
    );
}

/// Two pages that share a content process, a page and the one that it opened, each have a media
/// process and a pipe of their own: the sound of one is muted alone.
fn test_media_process_sound_of_one_page_is_muted_alone() {
    let directory = tempfile::tempdir().expect("A directory for the sound");
    let file = directory.path().join("sound");
    let MediaPage {
        servo_test,
        webview: _first,
        delegate: _delegate,
        server,
        url,
        list,
    } = media_page_with(
        true,
        &format!(
            "identity sync=true ! filesink append=true buffer-mode=unbuffered location={}",
            file.display()
        ),
    );
    let delegate = Rc::new(Opener {
        servo_test_context: servo_test.rendering_context.clone(),
        opened: Default::default(),
    });
    let opener = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(url)
        .delegate(delegate.clone())
        .build();
    assert!(wait_for_title(&servo_test, &opener, "media"));
    let _ = evaluate_javascript(
        &servo_test,
        opener.clone(),
        "window.popup = window.open('popup')",
    );
    assert!(comes_true(
        &servo_test,
        &opener,
        "typeof popup.play === 'function'"
    ));
    let popup = delegate
        .opened
        .borrow()
        .clone()
        .expect("The popup should have a web view");

    let before = content_processes(&list);
    popup.set_muted(true);
    let _ = evaluate_javascript(&servo_test, opener.clone(), "popup.play()");
    ends(&servo_test, &opener, "popup.seconds");
    let muted = samples_of(&file).len();
    // Frames of two samples, 48,000 in a second.
    assert!(muted > 96_000, "The device should be given the clip");
    assert_eq!(loud(&file, 0), 0, "The muted page was heard");

    let _ = evaluate_javascript(&servo_test, opener.clone(), "play()");
    ends(&servo_test, &opener, "window.seconds");
    assert!(loud(&file, muted) > 0, "The other page should be heard");
    let media = content_processes(&list)
        .into_iter()
        .filter(|process| !before.contains(process))
        .count();
    assert_eq!(media, 2, "Each page should have a media process of its own");

    // Unmuted while its media process runs.
    let unmuted = samples_of(&file).len();
    popup.set_muted(false);
    let _ = evaluate_javascript(
        &servo_test,
        opener.clone(),
        "popup.seconds = 0; popup.video.remove(); popup.play()",
    );
    ends(&servo_test, &opener, "popup.seconds");
    assert!(loud(&file, unmuted) > 0, "The page should be heard again");
    server.close();
}
