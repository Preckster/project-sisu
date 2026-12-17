// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The steps of the check of the downloads (`check_downloads.rs`).

use super::*;

impl Script {
    /// The page test of downloads (`check_downloads.rs`): the window is on the page of the server,
    /// and the files go to `folder`.
    pub fn downloads(
        server: check_downloads::Server,
        folder: PathBuf,
        screenshot: Option<PathBuf>,
    ) -> Self {
        Script {
            stage: Stage::Downloads {
                step: 0,
                asked: false,
            },
            download_plan: Some((server, folder)),
            ..Script::screenshot_only_with(screenshot)
        }
    }

    /// Tells the script what the window says of downloads. Call it before [`Script::poll`].
    pub fn see_downloads(&mut self, facts: DownloadFacts) {
        self.downloads = facts;
    }

    /// What the window said of downloads when the page test last looked, for the message of a
    /// step that never came true.
    pub fn downloads_seen(&self) -> Option<String> {
        self.download_plan
            .as_ref()
            .map(|_| check_downloads::found(&self.downloads))
    }

    /// One step of the page test of downloads: it is asked, and then waits until the window shows
    /// what it should ([`check_downloads::holds`]). After the last, the window settles for its
    /// screenshot, as the other checks do.
    pub(super) fn downloads_step(
        &mut self,
        step: usize,
        asked: bool,
        redraws: u64,
    ) -> Option<Action> {
        let (server, folder) = self.download_plan.clone()?;
        let plan = check_downloads::plan(&server);
        let Some(current) = plan.get(step) else {
            return self.settle(redraws);
        };
        if !asked {
            self.stage = Stage::Downloads { step, asked: true };
            if let Some(action) = current.ask.clone() {
                return Some(action);
            }
        }
        if !check_downloads::holds(current, &self.downloads, &folder) {
            return None;
        }
        self.report.push(current.said.to_owned());
        // A picture of the window at this step, beside the final one, if one was asked for.
        if let Some(path) = current.shot.and_then(|word| self.tour_shot(word)) {
            self.stage = Stage::DownloadsShot { step };
            return Some(Action::Screenshot(path));
        }
        self.stage = Stage::Downloads {
            step: step + 1,
            asked: false,
        };
        None
    }
}
