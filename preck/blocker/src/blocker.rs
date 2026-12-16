// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The blocker: the rules in use, and the one place that answers (BQ1, BC9, BC10, BC11).
//!
//! A [`Blocker`] is made at the start of the program and shared. It reads the lists in a thread of
//! its own ([`Blocker::start`]); a question that comes in meanwhile waits until the blocker can
//! answer, or until it is known that it cannot start (BQ1). When newer lists arrive ([`Blocker::offer`]) the
//! rules are built beside the ones that are answering, and take their place when they are ready
//! (BC11); a file that fails is not used, and the blocker goes on with the lists it had (BC10).

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use crate::file::{self, Limits, ListEntry, Named, Refusal};
use crate::request::{Answer, Question};
use crate::rules::Rules;
use crate::start::{self, Held};

/// A lists file the start may read: its path, and what the build or the acceptance wrote down of
/// it (BC2). BC9 gives two: the file in the profile, then the file in the package.
#[derive(Clone, Debug)]
pub struct Source {
    pub path: PathBuf,
    pub named: Named,
}

/// What the blocker can say of itself.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum State {
    /// The lists are being read. Questions wait.
    Starting,
    /// Answering, with the lists of this date and SHA-256. `lists` is what the page of licences
    /// and notices shows (BL8).
    Ready {
        date: String,
        sha256: String,
        lists: Vec<ListEntry>,
        /// The notices of the file, for the page of licences and notices (BL8).
        notices: String,
    },
    /// No file passed: the blocker cannot start, and the site button says so (its rule SE6).
    /// Every request is let go.
    NotWorking(String),
}

/// What became of a file offered to a blocker that is running.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Offer {
    /// It passed every check, and its rules now answer.
    Accepted { date: String },
    /// It did not. The blocker goes on with the lists it had.
    Refused(Refusal),
}

struct Loaded {
    rules: Rules,
    date: String,
    sha256: String,
    lists: Vec<ListEntry>,
    notices: String,
}

enum Inner {
    Starting,
    Ready(Arc<Loaded>),
    NotWorking(String),
}

struct Shared {
    inner: Mutex<Inner>,
    /// SHA-256 of the files that arrived as the index names them and failed a later check
    /// (BC10). Forgotten when the browser is updated, which is when it is made again.
    unusable: Mutex<HashSet<String>>,
    changed: Condvar,
}

/// The blocker. Cheap to clone, and the same blocker in every clone.
#[derive(Clone)]
pub struct Blocker {
    shared: Arc<Shared>,
    limits: Limits,
}

impl Blocker {
    /// A blocker that is starting and has no lists yet. [`Blocker::start`] is the usual way;
    /// this one is for a caller that reads the lists itself and calls [`Blocker::install`].
    pub fn starting() -> Blocker {
        Blocker {
            shared: Arc::new(Shared {
                inner: Mutex::new(Inner::Starting),
                unusable: Mutex::new(HashSet::new()),
                changed: Condvar::new(),
            }),
            limits: Limits::default(),
        }
    }

    /// Reads the sources in a thread of its own, checks each (BC1 to BC8), and answers from the
    /// newest that passes (BC9). Until then every question waits (BQ1). Put the file in the
    /// profile first. `slow` makes reading take that much longer: it is there for the test of
    /// BT5, which has to be able to make the start slow, and is `None` otherwise.
    pub fn start(sources: Vec<Source>, slow: Option<Duration>) -> Blocker {
        let blocker = Blocker::starting();
        let worker = blocker.clone();
        thread::Builder::new()
            .name("blocker-start".into())
            .spawn(move || {
                if let Some(slow) = slow {
                    thread::sleep(slow);
                }
                worker.read_sources(&sources);
            })
            .expect("a thread for the blocker's start");
        blocker
    }

    fn read_sources(&self, sources: &[Source]) {
        let mut passed = Vec::new();
        let mut failures = Vec::new();
        for source in sources {
            let result = std::fs::read(&source.path)
                .map_err(|error| format!("it could not be read: {error}"))
                .and_then(|bytes| {
                    file::read(&bytes, &source.named, None, &self.limits)
                        .map_err(|refusal| refusal.to_string())
                });
            match result {
                Ok(accepted) => {
                    let date = accepted.file.date.clone();
                    passed.push((
                        date.clone(),
                        Loaded {
                            rules: accepted.rules,
                            date,
                            sha256: accepted.file.sha256.clone(),
                            lists: accepted.file.lists.clone(),
                            notices: accepted.file.notices.clone(),
                        },
                    ));
                },
                Err(why) => failures.push(format!("{}: {why}", source.path.display())),
            }
        }
        // BC9.
        let next = match start::newest(passed) {
            Some((_, loaded)) => Inner::Ready(Arc::new(loaded)),
            None => Inner::NotWorking(if failures.is_empty() {
                "no lists file was named".to_owned()
            } else {
                failures.join("; ")
            }),
        };
        let mut inner = self.lock();
        // A file offered while the start was reading may have got there first.
        if matches!(*inner, Inner::Starting) {
            *inner = next;
        }
        self.shared.changed.notify_all();
    }

    /// Puts rules of the caller's own making in place, as a start would. Returns whether the
    /// blocker was still starting; if it was not, nothing is changed.
    pub fn install(&self, accepted: file::Accepted) -> bool {
        let mut inner = self.lock();
        if !matches!(*inner, Inner::Starting) {
            return false;
        }
        *inner = Inner::Ready(Arc::new(Loaded {
            date: accepted.file.date.clone(),
            sha256: accepted.file.sha256.clone(),
            lists: accepted.file.lists.clone(),
            notices: accepted.file.notices.clone(),
            rules: accepted.rules,
        }));
        self.shared.changed.notify_all();
        true
    }

    /// The answer for a question. While the lists are being read it waits (BQ1). If the blocker
    /// cannot start, the answer is "let go": the person is told by the site button (its rule SE6),
    /// not by a page that does not load.
    pub fn ask(&self, question: &Question) -> Answer {
        let loaded = {
            let mut inner = self.lock();
            while matches!(*inner, Inner::Starting) {
                inner = self
                    .shared
                    .changed
                    .wait(inner)
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
            }
            match &*inner {
                Inner::Ready(loaded) => Arc::clone(loaded),
                _ => return Answer::LetGo,
            }
        };
        // The rules are asked outside the lock, so a question does not wait for another.
        loaded.rules.ask(question)
    }

    /// What the blocker is doing now. Does not wait.
    pub fn state(&self) -> State {
        match &*self.lock() {
            Inner::Starting => State::Starting,
            Inner::Ready(loaded) => State::Ready {
                date: loaded.date.clone(),
                sha256: loaded.sha256.clone(),
                lists: loaded.lists.clone(),
                notices: loaded.notices.clone(),
            },
            Inner::NotWorking(why) => State::NotWorking(why.clone()),
        }
    }

    /// Waits until the start has ended, and says how.
    pub fn wait_for_start(&self) -> State {
        let mut inner = self.lock();
        while matches!(*inner, Inner::Starting) {
            inner = self
                .shared
                .changed
                .wait(inner)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
        drop(inner);
        self.state()
    }

    /// Newer lists, as the updater (#221) hands them over once it has fetched them. The checks of
    /// section 7 are made, the rules are built beside the ones that are answering, and take their
    /// place when they are ready (BC11); nothing is said (the document's section 10 of own
    /// requests). A file that fails changes nothing (BC10), and if it arrived as the index names
    /// it, it is not asked for a second time ([`Blocker::worth_fetching`]).
    pub fn offer(&self, bytes: &[u8], named: &Named) -> Offer {
        let in_use = match &*self.lock() {
            Inner::Ready(loaded) => Some(loaded.date.clone()),
            _ => None,
        };
        match file::read(bytes, named, in_use.as_deref(), &self.limits) {
            Ok(accepted) => {
                let date = accepted.file.date.clone();
                let loaded = Arc::new(Loaded {
                    date: date.clone(),
                    sha256: accepted.file.sha256.clone(),
                    lists: accepted.file.lists.clone(),
                    notices: accepted.file.notices.clone(),
                    rules: accepted.rules,
                });
                let mut inner = self.lock();
                *inner = Inner::Ready(loaded);
                self.shared.changed.notify_all();
                Offer::Accepted { date }
            },
            Err(refusal) => {
                if refusal.rule.arrived_as_named() {
                    self.shared
                        .unusable
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner())
                        .insert(named.sha256.clone());
                }
                Offer::Refused(refusal)
            },
        }
    }

    /// Whether a file that the index names should be fetched at all, and why (section 7.4).
    pub fn worth_fetching(&self, named: &Named) -> (bool, &'static str) {
        let held = match &*self.lock() {
            Inner::Ready(loaded) => Some(Held {
                date: loaded.date.clone(),
                sha256: loaded.sha256.clone(),
            }),
            _ => None,
        };
        let unusable = self
            .shared
            .unusable
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        start::worth_fetching(named, held.as_ref(), &unusable, &self.limits)
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.shared
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl Source {
    /// A file that nobody has named: given to the program by hand, as `preck-shell --lists FILE`
    /// does. It is named by what it holds, its length, its SHA-256 and the date of its own table
    /// of contents, so BC1 and BC2 pass whatever it is, and every other check (BC3 to BC8) is
    /// made. Real files are named by the index, or by the build for the file in the package.
    pub fn from_file(path: impl Into<PathBuf>) -> std::io::Result<Source> {
        let path = path.into();
        let bytes = std::fs::read(&path)?;
        let date = file::own_date(&bytes, &Limits::default()).unwrap_or_default();
        let named = Named::of(&bytes, date);
        Ok(Source { path, named })
    }
}

impl Blocker {
    /// A blocker that is ready at once, with rules built from the text of lists and no file
    /// behind them: none of the checks of section 7 is made. For a test of something that is not
    /// the file, such as the engine's request path (`preck/shell/tests/blocker_page.rs`); a
    /// program uses [`Blocker::start`].
    pub fn from_list_texts<S: AsRef<str>>(texts: &[S]) -> Blocker {
        let blocker = Blocker::starting();
        let (rules, _) = Rules::build(texts);
        *blocker.lock() = Inner::Ready(Arc::new(Loaded {
            rules,
            date: String::new(),
            sha256: String::new(),
            lists: Vec::new(),
            notices: String::new(),
        }));
        blocker
    }
}
