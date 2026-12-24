// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The thread that writes a download to its file (rules DL4, DL9 and DL12 of
//! `docs/design/ux/downloads.md`).
//!
//! It reads what arrives from a source that is not named here (the engine's answer, turned into
//! [`Incoming`] by `engine.rs`), writes it to `name.part`, and when the whole file has come gives
//! it its name. The window reads how far it is from [`Transfer::progress`] and never waits for
//! the thread. Stopping is a flag: the thread drops its source, which stops the transfer in the
//! engine.

use std::fs::OpenOptions;
use std::io::{Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::download::{mark_from_internet, move_into_place};
use crate::strings::downloads as words;

/// What comes from the source, in order.
#[derive(Debug)]
pub enum Incoming {
    /// The first thing that a file we asked for says: the status of the answer. A file that a
    /// navigation handed over has no such event.
    Answer {
        status: u16,
        /// How long the body is, if the server said so and sent it as it is.
        length: Option<u64>,
    },
    Data(Vec<u8>),
    Done,
    Failed(String),
}

/// One look at the source.
#[derive(Debug)]
pub enum Poll {
    Event(Incoming),
    /// Nothing came in the time that was given.
    Idle,
    /// The source is gone, with no end.
    Closed,
}

/// How a transfer ended.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Outcome {
    Finished,
    Failed(String),
    /// Stopped by [`Transfer::stop`].
    Stopped,
}

/// How far it is, and whether it ended.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Progress {
    pub received: u64,
    pub outcome: Option<Outcome>,
    /// The path the file took at the end, when its name was taken meanwhile (rule DL2).
    pub moved_to: Option<PathBuf>,
}

/// What a transfer needs to know.
#[derive(Clone, Debug)]
pub struct Job {
    /// The file while it arrives, and the name it takes at the end.
    pub part: PathBuf,
    pub path: PathBuf,
    /// The byte that the file goes on from (0 for a new one); the `.part` is cut to it.
    pub start_at: u64,
    /// The address, for the mark of the internet (rule DL12).
    pub address: String,
    /// Whether the first event is an answer to look at, and whether it must say 206.
    pub expect_answer: bool,
    pub partial: bool,
    /// How long the whole file is, for a file that a navigation handed over (it has no answer to
    /// read it from).
    pub total: Option<u64>,
}

/// A running transfer.
pub struct Transfer {
    shared: Arc<Mutex<Progress>>,
    stop: Arc<AtomicBool>,
}

impl Transfer {
    /// Starts the thread. `wake` is called, on that thread, when the progress changed; it must be
    /// quick.
    pub fn spawn(
        job: Job,
        mut source: impl FnMut(Duration) -> Poll + Send + 'static,
        wake: impl Fn() + Send + 'static,
    ) -> Transfer {
        let shared = Arc::new(Mutex::new(Progress {
            received: job.start_at,
            ..Progress::default()
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let thread_shared = shared.clone();
        let thread_stop = stop.clone();
        std::thread::spawn(move || {
            let outcome = run(&job, &mut source, &thread_shared, &thread_stop, &wake);
            // The source goes first: dropping it is what stops the transfer in the engine.
            drop(source);
            thread_shared
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .outcome = Some(outcome);
            wake();
        });
        Transfer { shared, stop }
    }

    /// Asks the thread to stop and to let go of its source. It ends within a moment.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    pub fn progress(&self) -> Progress {
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

impl Drop for Transfer {
    fn drop(&mut self) {
        self.stop();
    }
}

/// How often the thread looks at the flag when nothing arrives.
const LOOK: Duration = Duration::from_millis(100);
/// How often the window is woken for progress.
const WAKE: Duration = Duration::from_millis(100);

fn failed_file(error: std::io::Error) -> Outcome {
    Outcome::Failed(words::fill(
        words::WHY_FILE,
        &[("error", &error.to_string())],
    ))
}

fn run(
    job: &Job,
    source: &mut impl FnMut(Duration) -> Poll,
    shared: &Arc<Mutex<Progress>>,
    stop: &AtomicBool,
    wake: &impl Fn(),
) -> Outcome {
    let mut file = None;
    let mut received = job.start_at;
    let mut answered = !job.expect_answer;
    // Where the file must end, if the server said how long it is: a file that ends before that
    // is a connection that was cut, whatever the engine says of it.
    let mut expected = if job.expect_answer { None } else { job.total };
    let mut last_wake = Instant::now();
    loop {
        if stop.load(Ordering::Relaxed) {
            return Outcome::Stopped;
        }
        let event = match source(LOOK) {
            Poll::Idle => continue,
            Poll::Closed => return Outcome::Failed(words::WHY_CUT.to_string()),
            Poll::Event(event) => event,
        };
        match event {
            Incoming::Answer { status, length } => {
                expected = length.map(|length| job.start_at + length);
                let good = if job.partial {
                    status == 206
                } else {
                    (200..300).contains(&status)
                };
                if !good {
                    return Outcome::Failed(if job.partial && status == 200 {
                        words::WHY_WHOLE_AGAIN.to_string()
                    } else {
                        words::fill(words::WHY_STATUS, &[("status", &status.to_string())])
                    });
                }
                answered = true;
            },
            Incoming::Failed(why) => {
                return Outcome::Failed(if why.is_empty() {
                    words::WHY_CUT.to_string()
                } else {
                    why
                });
            },
            Incoming::Data(bytes) => {
                if !answered {
                    return Outcome::Failed(words::WHY_CUT.to_string());
                }
                if file.is_none() {
                    file = match open(job) {
                        Ok(opened) => Some(opened),
                        Err(error) => return failed_file(error),
                    };
                }
                let Some(out) = file.as_mut() else {
                    return Outcome::Failed(words::WHY_CUT.to_string());
                };
                if let Err(error) = out.write_all(&bytes) {
                    return failed_file(error);
                }
                received += bytes.len() as u64;
                shared.lock().unwrap_or_else(|e| e.into_inner()).received = received;
                if last_wake.elapsed() >= WAKE {
                    last_wake = Instant::now();
                    wake();
                }
            },
            Incoming::Done => {
                if !answered || expected.is_some_and(|expected| received != expected) {
                    return Outcome::Failed(words::WHY_CUT.to_string());
                }
                // A file of no bytes has had no data event: it is made now.
                if file.is_none() {
                    file = match open(job) {
                        Ok(opened) => Some(opened),
                        Err(error) => return failed_file(error),
                    };
                }
                if let Some(mut out) = file.take() &&
                    let Err(error) = out.flush().and_then(|()| out.sync_all())
                {
                    return failed_file(error);
                }
                // A name that was taken meanwhile is not replaced: the file takes the next free
                // one, and the window is told (rule DL2).
                match move_into_place(&job.part, &job.path) {
                    Ok(placed) => {
                        let mut progress = shared.lock().unwrap_or_else(|e| e.into_inner());
                        progress.received = received;
                        if placed != job.path {
                            progress.moved_to = Some(placed);
                        }
                    },
                    Err(error) => return failed_file(error),
                }
                return Outcome::Finished;
            },
        }
    }
}

/// Opens `name.part`: new, with the mark of the internet before the first byte (rule DL12), or
/// cut to where the earlier transfer ended.
fn open(job: &Job) -> std::io::Result<std::fs::File> {
    if job.start_at == 0 {
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&job.part)?;
        // A file system with no streams cannot hold the mark; that is not an error (rule DL12).
        let _ = mark_from_internet(&job.part, &job.address);
        Ok(file)
    } else {
        let mut file = OpenOptions::new().write(true).open(&job.part)?;
        file.set_len(job.start_at)?;
        file.seek(SeekFrom::Start(job.start_at))?;
        Ok(file)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};

    use super::*;

    fn source(events: Receiver<Incoming>) -> impl FnMut(Duration) -> Poll + Send + 'static {
        move |wait| match events.recv_timeout(wait) {
            Ok(event) => Poll::Event(event),
            Err(RecvTimeoutError::Timeout) => Poll::Idle,
            Err(RecvTimeoutError::Disconnected) => Poll::Closed,
        }
    }

    fn job(folder: &std::path::Path, start_at: u64, partial: bool) -> Job {
        Job {
            part: folder.join("a.bin.part"),
            path: folder.join("a.bin"),
            start_at,
            address: "https://example.org/a.bin".to_string(),
            expect_answer: true,
            partial,
            total: None,
        }
    }

    /// The end of a transfer. The thread writes to a real file, and on a busy machine closing a
    /// file that was cut to nothing and written again, or syncing one, can take many seconds (a
    /// limit of five failed once, issue #1144). The limit is only there so that a test whose
    /// transfer never ends fails instead of standing still.
    fn wait_for(transfer: &Transfer) -> Progress {
        let limit = Instant::now() + Duration::from_secs(60);
        while Instant::now() < limit {
            let progress = transfer.progress();
            if progress.outcome.is_some() {
                return progress;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        panic!("the transfer did not end");
    }

    #[test]
    fn a_file_is_written_to_its_part_and_takes_its_name_at_the_end() {
        let folder = tempfile::tempdir().expect("a folder");
        let (sender, events) = channel();
        let transfer = Transfer::spawn(job(folder.path(), 0, false), source(events), || {});
        sender
            .send(Incoming::Answer {
                status: 200,
                length: None,
            })
            .expect("sent");
        sender
            .send(Incoming::Data(b"hello ".to_vec()))
            .expect("sent");
        sender
            .send(Incoming::Data(b"world".to_vec()))
            .expect("sent");
        // The part is there while the file arrives, and the name is not.
        for _ in 0..100 {
            if transfer.progress().received == 11 {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(folder.path().join("a.bin.part").is_file());
        assert!(!folder.path().join("a.bin").exists());
        sender.send(Incoming::Done).expect("sent");
        let progress = wait_for(&transfer);
        assert_eq!(progress.outcome, Some(Outcome::Finished));
        assert_eq!(progress.received, 11);
        assert_eq!(
            std::fs::read(folder.path().join("a.bin")).expect("the file"),
            b"hello world"
        );
        assert!(!folder.path().join("a.bin.part").exists());
    }

    #[test]
    fn a_name_that_was_taken_meanwhile_is_not_replaced() {
        let folder = tempfile::tempdir().expect("a folder");
        let (sender, events) = channel();
        let transfer = Transfer::spawn(job(folder.path(), 0, false), source(events), || {});
        sender
            .send(Incoming::Answer {
                status: 200,
                length: None,
            })
            .expect("sent");
        sender.send(Incoming::Data(b"new".to_vec())).expect("sent");
        for _ in 0..100 {
            if transfer.progress().received == 3 {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        // Somebody made a file of the name while the transfer was running.
        std::fs::write(folder.path().join("a.bin"), b"theirs").expect("a file");
        sender.send(Incoming::Done).expect("sent");
        let progress = wait_for(&transfer);
        assert_eq!(progress.outcome, Some(Outcome::Finished));
        assert_eq!(progress.moved_to, Some(folder.path().join("a (1).bin")));
        assert_eq!(
            std::fs::read(folder.path().join("a.bin")).expect("their file"),
            b"theirs"
        );
        assert_eq!(
            std::fs::read(folder.path().join("a (1).bin")).expect("the new file"),
            b"new"
        );
        assert!(!folder.path().join("a.bin.part").exists());
    }

    #[test]
    fn a_file_of_no_bytes_is_made() {
        let folder = tempfile::tempdir().expect("a folder");
        let (sender, events) = channel();
        let transfer = Transfer::spawn(job(folder.path(), 0, false), source(events), || {});
        sender
            .send(Incoming::Answer {
                status: 200,
                length: None,
            })
            .expect("sent");
        sender.send(Incoming::Done).expect("sent");
        assert_eq!(wait_for(&transfer).outcome, Some(Outcome::Finished));
        assert_eq!(
            std::fs::read(folder.path().join("a.bin")).expect("the file"),
            b""
        );
    }

    #[test]
    fn a_file_that_ends_before_the_length_the_server_gave_is_a_connection_that_was_cut() {
        let folder = tempfile::tempdir().expect("a folder");
        let (sender, events) = channel();
        let transfer = Transfer::spawn(job(folder.path(), 0, false), source(events), || {});
        sender
            .send(Incoming::Answer {
                status: 200,
                length: Some(10),
            })
            .expect("sent");
        sender
            .send(Incoming::Data(b"hello".to_vec()))
            .expect("sent");
        sender.send(Incoming::Done).expect("sent");
        let progress = wait_for(&transfer);
        assert_eq!(
            progress.outcome,
            Some(Outcome::Failed("the connection was cut".to_string()))
        );
        assert!(
            !folder.path().join("a.bin").exists(),
            "half a file never has the name"
        );

        // The same for a file that a navigation handed over, whose length came with it, and one
        // that goes on from a byte: the rest is counted from there.
        let (sender, events) = channel();
        let mut handed = job(folder.path(), 0, false);
        handed.expect_answer = false;
        handed.total = Some(8);
        let transfer = Transfer::spawn(handed, source(events), || {});
        sender
            .send(Incoming::Data(b"hello".to_vec()))
            .expect("sent");
        sender.send(Incoming::Done).expect("sent");
        assert!(matches!(
            wait_for(&transfer).outcome,
            Some(Outcome::Failed(_))
        ));

        std::fs::write(folder.path().join("a.bin.part"), b"hello ").expect("a part");
        let (sender, events) = channel();
        let transfer = Transfer::spawn(job(folder.path(), 6, true), source(events), || {});
        sender
            .send(Incoming::Answer {
                status: 206,
                length: Some(5),
            })
            .expect("sent");
        sender
            .send(Incoming::Data(b"world".to_vec()))
            .expect("sent");
        sender.send(Incoming::Done).expect("sent");
        assert_eq!(wait_for(&transfer).outcome, Some(Outcome::Finished));
    }

    #[test]
    fn stopping_ends_the_thread_and_keeps_the_part() {
        let folder = tempfile::tempdir().expect("a folder");
        let (sender, events) = channel();
        let transfer = Transfer::spawn(job(folder.path(), 0, false), source(events), || {});
        sender
            .send(Incoming::Answer {
                status: 200,
                length: None,
            })
            .expect("sent");
        sender.send(Incoming::Data(vec![7; 1000])).expect("sent");
        std::thread::sleep(Duration::from_millis(150));
        transfer.stop();
        let progress = wait_for(&transfer);
        assert_eq!(progress.outcome, Some(Outcome::Stopped));
        assert_eq!(progress.received, 1000);
        assert_eq!(
            std::fs::metadata(folder.path().join("a.bin.part"))
                .expect("the part")
                .len(),
            1000
        );
        // The source was let go, which is what stops the transfer in the engine.
        for _ in 0..50 {
            if sender.send(Incoming::Data(vec![0])).is_err() {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("the source was not dropped");
    }

    #[test]
    fn a_resumed_file_goes_on_from_its_byte_and_needs_a_206() {
        let folder = tempfile::tempdir().expect("a folder");
        std::fs::write(folder.path().join("a.bin.part"), b"hello WRONG").expect("a part");
        let (sender, events) = channel();
        let transfer = Transfer::spawn(job(folder.path(), 6, true), source(events), || {});
        sender
            .send(Incoming::Answer {
                status: 206,
                length: None,
            })
            .expect("sent");
        sender
            .send(Incoming::Data(b"world".to_vec()))
            .expect("sent");
        sender.send(Incoming::Done).expect("sent");
        assert_eq!(wait_for(&transfer).outcome, Some(Outcome::Finished));
        assert_eq!(
            std::fs::read(folder.path().join("a.bin")).expect("the file"),
            b"hello world"
        );

        // A server that sends the whole file again instead of the rest is not believed.
        std::fs::write(folder.path().join("b.bin.part"), b"hello ").expect("a part");
        let mut again = job(folder.path(), 6, true);
        again.part = folder.path().join("b.bin.part");
        again.path = folder.path().join("b.bin");
        let (sender, events) = channel();
        let transfer = Transfer::spawn(again, source(events), || {});
        sender
            .send(Incoming::Answer {
                status: 200,
                length: None,
            })
            .expect("sent");
        let outcome = wait_for(&transfer).outcome;
        assert_eq!(
            outcome,
            Some(Outcome::Failed(words::WHY_WHOLE_AGAIN.to_string()))
        );
        assert!(!folder.path().join("b.bin").exists());
    }

    #[test]
    fn a_bad_status_a_cut_connection_and_a_failure_are_failures() {
        let folder = tempfile::tempdir().expect("a folder");
        let (sender, events) = channel();
        let transfer = Transfer::spawn(job(folder.path(), 0, false), source(events), || {});
        sender
            .send(Incoming::Answer {
                status: 404,
                length: None,
            })
            .expect("sent");
        assert_eq!(
            wait_for(&transfer).outcome,
            Some(Outcome::Failed("the server answered 404".to_string()))
        );

        let (sender, events) = channel();
        let transfer = Transfer::spawn(job(folder.path(), 0, false), source(events), || {});
        sender
            .send(Incoming::Answer {
                status: 200,
                length: None,
            })
            .expect("sent");
        sender.send(Incoming::Data(vec![1; 10])).expect("sent");
        drop(sender);
        assert_eq!(
            wait_for(&transfer).outcome,
            Some(Outcome::Failed(words::WHY_CUT.to_string()))
        );
        assert!(!folder.path().join("a.bin").exists());
    }

    #[test]
    fn a_folder_that_is_gone_is_said_in_words() {
        let folder = tempfile::tempdir().expect("a folder");
        let mut gone = job(folder.path(), 0, false);
        gone.part = folder.path().join("missing").join("a.bin.part");
        let (sender, events) = channel();
        let transfer = Transfer::spawn(gone, source(events), || {});
        sender
            .send(Incoming::Answer {
                status: 200,
                length: None,
            })
            .expect("sent");
        sender.send(Incoming::Data(vec![1])).expect("sent");
        let outcome = wait_for(&transfer).outcome;
        assert!(
            matches!(&outcome, Some(Outcome::Failed(why)) if why.starts_with("the file could not be written")),
            "{outcome:?}"
        );
    }
}
