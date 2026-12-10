// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! One isolated run: start the engine, load a page, collect what is wanted, stop the engine.

use std::time::Duration;

use crate::error::{Error, Result};
use crate::shell::{Shell, ShellOptions};
use crate::webdriver::Client;

/// What a run is told to do.
#[derive(Clone, Debug)]
pub struct LoadOptions {
    pub shell: ShellOptions,
    /// How long loading the page may take.
    pub page_load_timeout: Duration,
    /// Print the WebDriver traffic to standard error as it happens.
    pub echo_webdriver: bool,
}

impl Default for LoadOptions {
    fn default() -> Self {
        LoadOptions {
            shell: ShellOptions::default(),
            page_load_timeout: Duration::from_secs(60),
            echo_webdriver: false,
        }
    }
}

/// What a page gave.
#[derive(Debug)]
pub struct Page {
    /// The address of the page after loading (it may differ from the one asked for).
    pub url: String,
    pub title: String,
    /// The visible text of the page.
    pub text: String,
    /// The page as a PNG file.
    pub screenshot_png: Vec<u8>,
}

/// An engine process and an open WebDriver session on it. Both are closed by [`Run::finish`] and,
/// if that is not called, when the value is dropped.
pub struct Run {
    shell: Shell,
    pub client: Client,
}

impl Run {
    /// Starts a new engine process, with a profile of its own, and opens a session on it.
    pub fn start(options: &LoadOptions) -> Result<Run> {
        let shell = Shell::start(&options.shell)?;
        let mut client = Client::new(shell.address(), options.echo_webdriver);
        client.new_session(options.page_load_timeout)?;
        Ok(Run { shell, client })
    }

    /// Closes the session, stops the engine and deletes its profile. Returns the WebDriver
    /// transcript of the run.
    pub fn finish(mut self) -> Vec<String> {
        let _ = self.client.delete_session();
        let transcript = self.client.transcript().to_vec();
        self.shell.stop(&mut self.client);
        transcript
    }

    /// The last part of what servoshell printed, for error messages.
    pub fn log_tail(&self) -> String {
        self.shell.log_tail()
    }

    /// The process ids of the engine's content processes; see [`Shell::content_processes`].
    pub fn content_processes(&self) -> Result<Vec<u32>> {
        self.shell.content_processes()
    }
}

/// Loads `url` in a new, isolated engine process and returns the page's screenshot and text.
pub fn load_page(url: &str, options: &LoadOptions) -> Result<Page> {
    let mut run = Run::start(options)?;
    let result = collect_page(&mut run, url);
    run.finish();
    result
}

/// Loads `url` in a run that is already started, and collects what the page gives.
pub fn collect_page(run: &mut Run, url: &str) -> Result<Page> {
    let client = &mut run.client;
    open_page(client, url)?;
    Ok(Page {
        url: client.current_url()?,
        title: client.title()?,
        text: client.page_text()?,
        screenshot_png: client.screenshot()?,
    })
}

/// Navigates to `url`. Fails when the engine ends on its "could not load" page, which WebDriver
/// itself reports as a success.
pub fn open_page(client: &mut Client, url: &str) -> Result<()> {
    client.navigate(url)?;
    match client.load_error()? {
        Some(reason) => Err(Error::new(format!(
            "the page could not be loaded: {url}: {reason}"
        ))),
        None => Ok(()),
    }
}

/// What reading one element over WebDriver gave, with the traffic that led to it.
#[derive(Debug)]
pub struct ElementReading {
    pub text: String,
    pub transcript: Vec<String>,
}

/// Opens a session on a new engine process, navigates to `url`, reads the text of the first
/// element that matches `selector`, and closes the session.
pub fn read_element(url: &str, selector: &str, options: &LoadOptions) -> Result<ElementReading> {
    let mut run = Run::start(options)?;
    let result = (|| -> Result<String> {
        open_page(&mut run.client, url)?;
        let element = run.client.find_element(selector)?;
        run.client.element_text(&element)
    })();
    let transcript = run.finish();
    Ok(ElementReading {
        text: result?,
        transcript,
    })
}
