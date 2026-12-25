// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The two ends of the sound of a media process (issue #460, `preck_media::sound`): the sink that
//! a player of a media process plays into, and the device of the first process.

use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use glib::subclass::prelude::*;
use gstreamer::prelude::*;
use gstreamer::subclass::prelude::*;
use gstreamer_audio::subclass::prelude::*;
use preck_media::sound::{CHANNELS, Device, FRAME_BYTES, Mixer, PERIOD, Period, RATE, Stream};

/// What the players of this media process write into. It is set once, before the first player.
static MIXER: OnceLock<Arc<Mixer>> = OnceLock::new();

/// In a media process: the sound of its players goes into `mixer`.
pub fn set_sound_output(mixer: Arc<Mixer>) {
    let _ = MIXER.set(mixer);
}

fn raw_caps() -> gstreamer::Caps {
    gstreamer::Caps::builder("audio/x-raw")
        .field("format", "F32LE")
        .field("rate", RATE as i32)
        .field("channels", CHANNELS as i32)
        .field("layout", "interleaved")
        .build()
}

/// The audio sink of one player in a media process. `None` if the process has no sound pipe.
pub(crate) fn sink() -> Option<gstreamer::Element> {
    let mixer = MIXER.get()?.clone();
    let sink = glib::Object::new::<MediaSoundSink>();
    let _ = sink.imp().mixer.set(mixer);
    Some(sink.upcast())
}

mod imp {
    use super::*;

    /// A sink with a clock of its own, which `GstAudioBaseSink` makes from what was written less
    /// what [`delay`](AudioSinkImpl::delay) says is on its way: what the pipe has taken.
    #[derive(Default)]
    pub struct MediaSoundSink {
        pub(super) mixer: OnceLock<Arc<Mixer>>,
        stream: Mutex<Option<Arc<Stream>>>,
    }

    impl MediaSoundSink {
        /// Not held while a write waits: `reset` must get through.
        fn stream(&self) -> Option<Arc<Stream>> {
            self.stream
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
        }

        fn set_stream(&self, stream: Option<Arc<Stream>>) {
            *self.stream.lock().unwrap_or_else(PoisonError::into_inner) = stream;
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for MediaSoundSink {
        const NAME: &'static str = "PreckMediaSoundSink";
        type Type = super::MediaSoundSink;
        type ParentType = gstreamer_audio::AudioSink;
    }

    impl ObjectImpl for MediaSoundSink {}
    impl GstObjectImpl for MediaSoundSink {}

    impl ElementImpl for MediaSoundSink {
        fn pad_templates() -> &'static [gstreamer::PadTemplate] {
            static TEMPLATES: OnceLock<Vec<gstreamer::PadTemplate>> = OnceLock::new();
            TEMPLATES.get_or_init(|| {
                vec![
                    gstreamer::PadTemplate::new(
                        "sink",
                        gstreamer::PadDirection::Sink,
                        gstreamer::PadPresence::Always,
                        &raw_caps(),
                    )
                    .expect("a pad template"),
                ]
            })
        }
    }

    impl BaseSinkImpl for MediaSoundSink {}
    impl AudioBaseSinkImpl for MediaSoundSink {}

    impl AudioSinkImpl for MediaSoundSink {
        fn open(&self) -> Result<(), gstreamer::LoggableError> {
            self.set_stream(self.mixer.get().map(|mixer| Arc::new(mixer.stream())));
            Ok(())
        }

        fn close(&self) -> Result<(), gstreamer::LoggableError> {
            self.set_stream(None);
            Ok(())
        }

        fn prepare(
            &self,
            _spec: &mut gstreamer_audio::AudioRingBufferSpec,
        ) -> Result<(), gstreamer::LoggableError> {
            Ok(())
        }

        fn unprepare(&self) -> Result<(), gstreamer::LoggableError> {
            Ok(())
        }

        fn write(&self, data: &[u8]) -> Result<i32, gstreamer::LoggableError> {
            if let Some(stream) = self.stream() {
                stream.write(data);
            }
            Ok(data.len() as i32)
        }

        fn delay(&self) -> u32 {
            self.stream().map_or(0, |stream| stream.delay())
        }

        fn reset(&self) {
            if let Some(stream) = self.stream() {
                stream.flush();
            }
        }
    }
}

glib::wrapper! {
    pub struct MediaSoundSink(ObjectSubclass<imp::MediaSoundSink>)
        @extends gstreamer_audio::AudioSink, gstreamer_audio::AudioBaseSink,
            gstreamer_base::BaseSink, gstreamer::Element, gstreamer::Object;
}

/// How long a device may take to ask for more before it counts as gone.
const DEVICE_PATIENCE: Duration = Duration::from_secs(2);
/// What the device itself holds, and how much of it is written at once, in microseconds.
const DEVICE_BUFFER: i64 = 80_000;
const DEVICE_PERIOD: i64 = 20_000;

/// A sound device of the first process. It is given samples of the one raw format of
/// `preck_media::sound`, so nothing here looks for the format of what it is given.
pub struct OutputDevice {
    pipeline: gstreamer::Pipeline,
    source: gstreamer_app::AppSrc,
    periods: u64,
}

impl OutputDevice {
    /// `sink` describes the element that plays, as `gst-launch` takes it: `autoaudiosink`. An
    /// error if it cannot be made or if the computer has no device.
    pub fn open(sink: &str) -> Result<OutputDevice, String> {
        let error = |error: &dyn std::fmt::Display| error.to_string();
        gstreamer::init().map_err(|e| error(&e))?;
        let output = gstreamer::parse::bin_from_description(sink, true).map_err(|e| error(&e))?;
        let source = gstreamer_app::AppSrc::builder()
            .caps(&raw_caps())
            .format(gstreamer::Format::Time)
            .build();
        let convert = gstreamer::ElementFactory::make("audioconvert")
            .build()
            .map_err(|e| error(&e))?;
        let resample = gstreamer::ElementFactory::make("audioresample")
            .build()
            .map_err(|e| error(&e))?;
        let pipeline = gstreamer::Pipeline::new();
        let elements = [
            source.upcast_ref(),
            &convert,
            &resample,
            output.upcast_ref(),
        ];
        pipeline.add_many(elements).map_err(|e| error(&e))?;
        gstreamer::Element::link_many(elements).map_err(|e| error(&e))?;
        // Made before anything can fail, so that a failure stops the pipeline.
        let device = OutputDevice {
            pipeline,
            source,
            periods: 0,
        };
        // This opens the device.
        device
            .pipeline
            .set_state(gstreamer::State::Ready)
            .map_err(|e| error(&e))?;
        for element in output.iterate_recurse().into_iter().flatten() {
            // What `autoaudiosink` takes when there is no device.
            let name = element.factory().map(|factory| factory.name());
            let chosen_by_auto = element
                .parent()
                .and_downcast::<gstreamer::Element>()
                .and_then(|parent| parent.factory())
                .is_some_and(|factory| factory.name() == "autoaudiosink");
            if chosen_by_auto && name.as_deref() == Some("fakesink") {
                return Err("there is no sound device".to_owned());
            }
            if element.has_property("buffer-time") {
                element.set_property("buffer-time", DEVICE_BUFFER);
                element.set_property("latency-time", DEVICE_PERIOD);
            }
        }
        device
            .pipeline
            .set_state(gstreamer::State::Playing)
            .map_err(|e| error(&e))?;
        Ok(device)
    }

    fn failed(&self) -> Option<String> {
        let bus = self.pipeline.bus()?;
        let message = bus.pop_filtered(&[gstreamer::MessageType::Error])?;
        match message.view() {
            gstreamer::MessageView::Error(error) => Some(error.error().to_string()),
            _ => None,
        }
    }
}

impl Device for OutputDevice {
    /// Waits until less than a period waits in front of the device.
    fn wait(&mut self) -> Result<(), String> {
        let start = Instant::now();
        loop {
            if let Some(error) = self.failed() {
                return Err(error);
            }
            if self.source.current_level_bytes() < (size_of::<Period>() as u64) {
                return Ok(());
            }
            if start.elapsed() > DEVICE_PATIENCE {
                return Err("the device takes nothing".to_owned());
            }
            thread::sleep(PERIOD / 4);
        }
    }

    fn play(&mut self, period: &Period) -> Result<(), String> {
        let bytes: Vec<u8> = period
            .iter()
            .flat_map(|sample| sample.to_le_bytes())
            .collect();
        let frames = (bytes.len() / FRAME_BYTES) as u64;
        let mut buffer = gstreamer::Buffer::from_mut_slice(bytes);
        let timing = buffer.get_mut().expect("a new buffer is writable");
        let time = |frames: u64| {
            gstreamer::ClockTime::from_nseconds(frames * 1_000_000_000 / u64::from(RATE))
        };
        timing.set_pts(time(self.periods * frames));
        timing.set_duration(time(frames));
        self.periods += 1;
        self.source
            .push_buffer(buffer)
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
}

impl Drop for OutputDevice {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(gstreamer::State::Null);
    }
}
