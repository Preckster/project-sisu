// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A script that was sent to a page whose content process ends before it has answered
//! (issue #1375).

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use embedder_traits::{WebDriverCommandMsg, WebDriverScriptCommand};
use servo::{JSValue, JavaScriptEvaluationError, WebView, WebViewBuilder};
use servo_base::generic_channel::{self, TryReceiveError};
use servo_base::id::BrowsingContextId;
use servo_config::opts;

use crate::common::{ServoTest, WebViewDelegateImpl};
use crate::{
    CONTENT_PROCESS_LIST_VARIABLE, comes_true, content_processes, kill, page, spin_for_at_most,
    wait_for_title,
};

tests![test_a_script_of_a_lost_process_is_answered];

type Answer = Rc<RefCell<Option<Result<JSValue, JavaScriptEvaluationError>>>>;

/// Sends `script` to the page and returns where its answer will be.
fn ask(webview: &WebView, script: &str) -> Answer {
    let answer = Answer::default();
    let kept = answer.clone();
    webview.evaluate_javascript(script, move |result| *kept.borrow_mut() = Some(result));
    answer
}

fn test_a_script_of_a_lost_process_is_answered() {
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

    let delegate = Rc::new(WebViewDelegateImpl::default());
    let tab = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(page("first"))
        .delegate(delegate.clone())
        .build();
    assert!(wait_for_title(&servo_test, &tab, "first"));
    let process = *content_processes(&list)
        .last()
        .expect("The tab should have a content process");

    // A script that never ends: the process has it, or gets it, and cannot answer.
    let answer = ask(&tab, "for (;;) {}");
    spin_for_at_most(&servo_test, Duration::from_secs(1), || true);
    assert_eq!(*answer.borrow(), None);
    kill(process);

    // A script that is sent as soon as the crash is told is answered too, whichever page gets it.
    spin_for_at_most(&servo_test, Duration::from_secs(10), || {
        delegate.crashes.get() == 0
    });
    assert_eq!(delegate.crashes.get(), 1);
    let at_once = ask(&tab, "1");
    spin_for_at_most(&servo_test, Duration::from_secs(10), || {
        answer.borrow().is_none() || at_once.borrow().is_none()
    });
    assert_eq!(
        *answer.borrow(),
        Some(Err(JavaScriptEvaluationError::InternalError))
    );
    assert!(at_once.borrow().is_some(), "no answer after the crash");

    // The answer to `at_once` may come before the crash page is there, and an address that is
    // loaded then can be lost. Wait until the crash page answers.
    assert!(comes_true(&servo_test, &tab, "true"), "no crash page");

    // WebDriver's way to run a script, whose answer has a channel of its own. The script that
    // never ends only shows that this channel closes when the process is lost: nothing here
    // keeps a clone of its sender.
    tab.load(page("second"));
    assert!(wait_for_title(&servo_test, &tab, "second"));
    let process = *content_processes(&list)
        .last()
        .expect("The tab should have a content process again");
    let (sender, receiver) = generic_channel::channel().expect("A channel for the answer");
    servo_test
        .servo()
        .execute_webdriver_command(WebDriverCommandMsg::ScriptCommand(
            BrowsingContextId::from(tab.id()),
            WebDriverScriptCommand::ExecuteScriptWithCallback("for (;;) {}".into(), sender),
        ));
    spin_for_at_most(&servo_test, Duration::from_secs(1), || true);
    assert!(matches!(receiver.try_recv(), Err(TryReceiveError::Empty)));
    kill(process);

    // servoshell keeps a clone of the sender to interrupt a script, so dropping the command
    // does not close the channel for it. A script that is sent between the loss and the crash
    // page has to be answered.
    spin_for_at_most(&servo_test, Duration::from_secs(10), || {
        delegate.crashes.get() == 1
    });
    assert_eq!(delegate.crashes.get(), 2);
    let (early_sender, early_receiver) =
        generic_channel::channel().expect("A channel for the answer");
    let _kept = early_sender.clone();
    servo_test
        .servo()
        .execute_webdriver_command(WebDriverCommandMsg::ScriptCommand(
            BrowsingContextId::from(tab.id()),
            WebDriverScriptCommand::ExecuteScriptWithCallback("1".into(), early_sender),
        ));
    let early = RefCell::new(None);
    spin_for_at_most(&servo_test, Duration::from_secs(10), || {
        *early.borrow_mut() = early_receiver.try_recv().ok();
        early.borrow().is_none()
    });
    assert_eq!(
        *early.borrow(),
        Some(Err(JavaScriptEvaluationError::InternalError))
    );

    let ended = RefCell::new(None);
    spin_for_at_most(&servo_test, Duration::from_secs(10), || {
        match receiver.try_recv() {
            Err(TryReceiveError::Empty) => true,
            Err(TryReceiveError::ReceiveError(error)) => {
                *ended.borrow_mut() = Some(format!("{error:?}"));
                false
            },
            Ok(result) => {
                *ended.borrow_mut() = Some(format!("{result:?}"));
                false
            },
        }
    });
    assert!(ended.borrow().is_some(), "WebDriver got no answer");
    println!("WebDriver: {:?}", ended.borrow());
}
