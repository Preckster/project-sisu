// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the window does in a run of `--check-smooth` (issue #1220): the clock, the inputs of
//! `smooth.rs`'s script, what it tells its recorder, and the report at the end.

use std::cell::RefCell;

use super::*;
use crate::smooth::{self, Do, Facts, Recorder, Script as SmoothScript};
use crate::smooth_probe::{Drawn, SAMPLE};

/// The clock of the run where the screen does not say its own rate.
const USUAL_RATE: u32 = 60;

/// Set while a step of the clock is on its way: a slow window gets no queue of them.
static STEP_PENDING: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug)]
pub(super) enum SmoothEvent {
    /// A step of the run's clock, sent at this time.
    Tick(Instant),
    /// A timed picture is on the screen.
    Shown,
}

pub(super) struct Run {
    began: Instant,
    script: SmoothScript,
    record: Recorder,
    pub(super) drawn: RefCell<Drawn>,
    page: (u32, u32),
}

impl Run {
    pub(super) fn new() -> Run {
        Run {
            began: Instant::now(),
            script: SmoothScript::default(),
            record: Recorder::default(),
            drawn: RefCell::default(),
            page: (0, 0),
        }
    }

    /// The engine has a new picture of the page of `size` pixels: it drew it in `paint`, and
    /// `copy` is what it took to get it into the window.
    pub(super) fn page(
        &mut self,
        size: (u32, u32),
        paint: Duration,
        copy: Duration,
        after_the_clock: Option<Duration>,
    ) {
        self.take_pictures();
        self.page = size;
        self.record.page(paint, copy);
        self.record.after_the_clock(after_the_clock);
        self.drawn.get_mut().changes += 1;
    }

    /// Gives the recorder the pictures that were drawn since the last call. It must come before
    /// anything newer is recorded.
    fn take_pictures(&mut self) {
        for at in self.drawn.get_mut().pictures.drain(..) {
            self.record
                .picture(at.saturating_duration_since(self.began));
        }
    }

    /// The run turns the wheel `rate` times a second.
    pub(super) fn subscription(&self, rate: Option<f64>) -> Subscription<Message> {
        let rate = rate.map_or(USUAL_RATE, |rate| rate.round() as u32);
        Subscription::batch([
            Subscription::run_with(rate, clock),
            window::frames().filter_map(|_| {
                SAMPLE
                    .swap(false, Ordering::SeqCst)
                    .then_some(Message::Smooth(SmoothEvent::Shown))
            }),
        ])
    }
}

/// A step of the clock, `rate` times a second: the wheel turns as often as the screen can show
/// it.
fn clock(rate: &u32) -> impl Stream<Item = Message> + use<> {
    let step = Duration::from_secs(1) / (*rate).max(1);
    iced::stream::channel(1, async move |mut output| {
        let (sender, mut receiver) = mpsc::unbounded::<Instant>();
        std::thread::spawn(move || {
            let mut next = Instant::now();
            loop {
                next += step;
                std::thread::sleep(next.saturating_duration_since(Instant::now()));
                if !STEP_PENDING.swap(true, Ordering::SeqCst) &&
                    sender.unbounded_send(Instant::now()).is_err()
                {
                    break;
                }
            }
        });
        while let Some(sent) = receiver.next().await {
            if output
                .send(Message::Smooth(SmoothEvent::Tick(sent)))
                .await
                .is_err()
            {
                break;
            }
        }
    })
}

impl App {
    pub(super) fn smooth_event(&mut self, event: SmoothEvent) -> Task<Message> {
        let loaded = self.frames > 0 && !self.engine.as_ref().is_some_and(Engine::is_loading);
        let Some(run) = self.smooth.as_deref_mut() else {
            return Task::none();
        };
        run.take_pictures();
        let sent = match event {
            SmoothEvent::Shown => {
                if let Some(drawn) = run.drawn.get_mut().timed.take() {
                    run.record.window(drawn.elapsed());
                }
                return Task::none();
            },
            SmoothEvent::Tick(sent) => sent,
        };
        STEP_PENDING.store(false, Ordering::SeqCst);
        if self.engine.is_none() {
            eprintln!("preck-shell: the check failed: the engine did not start");
            EXIT_CODE.store(1, Ordering::Relaxed);
            return exit();
        }
        let now = sent.saturating_duration_since(run.began);
        let Some(action) = run.script.tick(now, loaded, &mut run.record) else {
            return Task::none();
        };
        match action {
            Do::Wheel { down } => {
                let size = self.page_size.unwrap_or_default();
                self.page_event(PageEvent::Wheel {
                    delta: mouse::ScrollDelta::Lines {
                        x: 0.0,
                        y: if down { -1.0 } else { 1.0 },
                    },
                    point: Point::new(size.width / 2.0, size.height / 2.0),
                })
            },
            Do::OpenTab | Do::CloseTab | Do::OpenMenu | Do::CloseMenu => {
                // The window shows something else from here on.
                run.drawn.get_mut().changes += 1;
                match action {
                    Do::OpenTab => self.run(Command::NewTab),
                    Do::CloseTab => self.run(Command::CloseTab),
                    _ => self.handle(Message::MenuButton),
                }
            },
            Do::Finish => self.smooth_finish(),
        }
    }

    fn smooth_finish(&mut self) -> Task<Message> {
        let Some(run) = self.smooth.take() else {
            return Task::none();
        };
        let scale = self.scale;
        let timing = self
            .engine
            .as_ref()
            .map(|engine| engine.clock().timing())
            .unwrap_or_default();
        let facts = Facts {
            version: crate::version::version().to_string(),
            release: !cfg!(debug_assertions),
            system: std::env::consts::OS,
            renderer: self.engine.as_ref().and_then(Engine::renderer_name),
            cores: std::thread::available_parallelism().map_or(0, usize::from),
            window: (
                (self.window_width * scale).round() as u32,
                (self.window_height * scale).round() as u32,
            ),
            page: run.page,
            refresh: timing.rate.map(|rate| rate.round() as u32),
            by_the_screen: timing.by_the_screen,
            window_drawer: crate::drawing::said(),
            window_adapter: crate::drawing::adapter(),
        };
        print!("{}", smooth::report(&facts, &run.record));
        // The program's own page must move; a person's page may be too short to.
        if self.options.address.is_none() && !run.record.page_moved() {
            eprintln!("preck-shell: the check failed: the page did not move");
            EXIT_CODE.store(1, Ordering::Relaxed);
        }
        exit()
    }
}
