// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `RemotePlayer` and the server, over the real channel, with a pretended player.

mod common;

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use common::*;
use ipc_channel::ipc;
use malloc_size_of_derive::MallocSizeOf;
use preck_media::{
    FromMedia, MAX_BACKLOG, MAX_PLAYERS, MAX_PUSH, MAX_PUSHES_IN_FLIGHT, Timeouts, ToMedia,
};
use servo_base::generic_channel::GenericCallback;
use servo_media::{Backend, SupportsMediaType};
use servo_media_player::video::{VideoFrame, VideoFrameRenderer};
use servo_media_player::{PlaybackState, PlayerError, PlayerEvent, StreamType};
use servo_media_traits::ClientContextId;

#[test]
fn a_clip_plays_from_start_to_end() {
    let (to_media, from_media, world, refusals, server) = server();
    let backend = remote(to_media, from_media, patient());
    let element = Element::new(&backend, 1, StreamType::Seekable);
    let handle = world.player(0);
    {
        let player = element.player.lock().unwrap();
        assert!(player.paused() && !player.muted() && !player.can_resume());
        assert_eq!((player.volume(), player.playback_rate()), (1.0, 1.0));
        player.set_download_buffering_enabled(true).unwrap();
        player.set_input_size(3000).unwrap();
        player.set_seekable(true).unwrap();
        player.set_mute(true).unwrap();
        player.set_volume(0.5).unwrap();
        player.set_playback_rate(2.0).unwrap();
        player.set_audio_track(0, true).unwrap();
        player.set_video_track(0, false).unwrap();
        player.play().unwrap();
        // The answers do not wait for the media process.
        assert!(!player.paused() && player.muted());
        assert_eq!((player.volume(), player.playback_rate()), (0.5, 2.0));
    }
    element.wait_for("playing", |event| {
        matches!(event, PlayerEvent::StateChanged(PlaybackState::Playing))
    });
    element
        .player
        .lock()
        .unwrap()
        .push_data(vec![1; 1000])
        .unwrap();
    let events = element.wait_for("the first frame", |event| {
        matches!(event, PlayerEvent::VideoFrameUpdated)
    });
    assert!(
        matches!(
            &events[..],
            [
                PlayerEvent::MetadataUpdated(metadata),
                PlayerEvent::DurationChanged(Some(_)),
                PlayerEvent::PositionChanged(_),
                PlayerEvent::VideoFrameUpdated,
            ] if metadata.width == 2
        ),
        "{events:?}"
    );
    assert_eq!(*element.frames.lock().unwrap(), [(2, 2, 1)]);
    until("the buffered range", || {
        element.player.lock().unwrap().buffered() == [0.0..1000.0]
    });
    assert_eq!(element.player.lock().unwrap().seekable(), [0.0..10.0]);
    element.player.lock().unwrap().end_of_stream().unwrap();
    element.wait_for("the end", |event| matches!(event, PlayerEvent::EndOfStream));
    element.player.lock().unwrap().pause().unwrap();
    assert!(element.player.lock().unwrap().can_resume());
    element.player.lock().unwrap().stop().unwrap();
    assert!(element.player.lock().unwrap().paused());
    until("the stop", || {
        handle.asked().last().map(String::as_str) == Some("stop")
    });
    assert_eq!(
        handle.asked(),
        [
            "download false",
            "download false",
            "size 3000",
            "seekable true",
            "mute true",
            "volume 0.5",
            "rate 2",
            "audio track 0 true",
            "video track 0 false",
            "play",
            "pause",
            "stop",
        ]
    );
    drop(element);
    until("the player to go", || handle.dropped.load(Ordering::SeqCst));
    assert_eq!(refusals.count(), 0);
    assert_eq!(backend.refusals().count(), 0);
    // The server ends with its content process.
    drop(backend);
    server.join().unwrap();
}

#[test]
fn bytes_arrive_whole_and_in_order_while_the_player_is_full() {
    let (to_media, from_media, world, refusals, _server) = server();
    let backend = remote(to_media, from_media, patient());
    let element = Element::new(&backend, 1, StreamType::Seekable);
    let handle = world.player(0);
    handle.full.store(true, Ordering::SeqCst);
    let mut sent = Vec::new();
    let sizes = [3, MAX_PUSH * 2 + 5, 1, 1, MAX_PUSH - 1, 7].into_iter();
    // 15 MiB, less than `MAX_BACKLOG`: more than may be in flight, and none of it refused.
    for (number, size) in sizes.cycle().take(30).enumerate() {
        let piece: Vec<u8> = (0..size).map(|at| (at + number) as u8).collect();
        sent.extend_from_slice(&piece);
        let player = element.player.lock().unwrap();
        // Never refused: the element would drop it.
        assert_eq!(player.push_data(piece), Ok(()));
    }
    element.player.lock().unwrap().end_of_stream().unwrap();
    std::thread::sleep(Duration::from_millis(200));
    assert!(handle.received.lock().unwrap().is_empty());
    assert!(!handle.ended.load(Ordering::SeqCst));
    handle.full.store(false, Ordering::SeqCst);
    element.wait_for("the end", |event| matches!(event, PlayerEvent::EndOfStream));
    assert!(*handle.received.lock().unwrap() == sent);
    assert_eq!(refusals.count(), 0);
}

#[test]
fn a_seek_asks_for_data_and_drops_what_came_before() {
    let (to_media, from_media, world, refusals, _server) = server();
    let backend = remote(to_media, from_media, patient());
    let element = Element::new(&backend, 1, StreamType::Seekable);
    let handle = world.player(0);
    handle.full.store(true, Ordering::SeqCst);
    // More than are in flight at once, so that some wait on either side.
    for _ in 0..20 {
        let player = element.player.lock().unwrap();
        player.push_data(vec![1; MAX_PUSH]).unwrap();
    }
    element.player.lock().unwrap().seek(5.0).unwrap();
    let lock = match element
        .wait_for("the seek's data", |event| {
            matches!(event, PlayerEvent::SeekData(1000, _))
        })
        .pop()
    {
        Some(PlayerEvent::SeekData(_, lock)) => lock,
        _ => unreachable!(),
    };
    // Still from the old place: the element has not begun the new fetch.
    element
        .player
        .lock()
        .unwrap()
        .push_data(vec![2; 9])
        .unwrap();
    element.player.lock().unwrap().end_of_stream().unwrap();
    handle.full.store(false, Ordering::SeqCst);
    lock.unlock(true);
    element
        .player
        .lock()
        .unwrap()
        .push_data(vec![3; 5])
        .unwrap();
    element.wait_for("the seek to end", |event| {
        matches!(event, PlayerEvent::SeekDone(5.0))
    });
    until("the new bytes", || {
        !handle.received.lock().unwrap().is_empty()
    });
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(*handle.received.lock().unwrap(), [3; 5]);
    assert_eq!(*handle.unlocked.lock().unwrap(), Some(true));
    assert!(!handle.ended.load(Ordering::SeqCst));
    assert_eq!(refusals.count(), 0);
}

#[test]
fn a_stop_drops_the_bytes_that_wait() {
    let (to_media, from_media, world, refusals, _server) = server();
    let backend = remote(to_media, from_media, patient());
    let element = Element::new(&backend, 1, StreamType::Seekable);
    let handle = world.player(0);
    handle.full.store(true, Ordering::SeqCst);
    for _ in 0..20 {
        let player = element.player.lock().unwrap();
        player.push_data(vec![1; MAX_PUSH]).unwrap();
    }
    element.player.lock().unwrap().stop().unwrap();
    until("the stop", || handle.asked().contains(&"stop".to_owned()));
    handle.full.store(false, Ordering::SeqCst);
    element
        .player
        .lock()
        .unwrap()
        .push_data(vec![3; 5])
        .unwrap();
    until("the new bytes", || {
        !handle.received.lock().unwrap().is_empty()
    });
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(*handle.received.lock().unwrap(), [3; 5]);
    assert_eq!(refusals.count(), 0);
}

#[test]
fn script_is_never_made_to_wait() {
    let (to_media, from_media, world, _refusals, _server) = server();
    let backend = remote(to_media, from_media, patient());
    let element = Element::new(&backend, 1, StreamType::Seekable);
    let handle = world.player(0);
    // The server is in this call for the rest of the test.
    handle.play_takes.store(3000, Ordering::SeqCst);
    let start = Instant::now();
    let player = element.player.lock().unwrap();
    player.play().unwrap();
    for turn in 0..2000 {
        player.set_mute(turn % 2 == 0).unwrap();
        player.push_data(vec![0; 100]).unwrap();
        let _ = (player.paused(), player.muted(), player.volume());
        let _ = (player.playback_rate(), player.can_resume());
        let _ = (player.buffered(), player.seekable());
    }
    assert!(
        start.elapsed() < Duration::from_millis(1500),
        "{:?}",
        start.elapsed()
    );
}

#[test]
fn a_server_that_ends_gives_every_player_an_error_at_once() {
    let (to_media, from_content) = ipc::channel::<ToMedia>().unwrap();
    let (to_content, from_media) = ipc::channel::<FromMedia>().unwrap();
    // Long timeouts: what tells is that the channel ends.
    let backend = remote(to_media, from_media, patient());
    let elements = [
        Element::new(&backend, 1, StreamType::Seekable),
        Element::new(&backend, 2, StreamType::Stream),
    ];
    let start = Instant::now();
    drop(to_content);
    drop(from_content);
    for element in &elements {
        element.wait_for_error();
    }
    assert!(start.elapsed() < Duration::from_secs(2));
    assert!(matches!(
        elements[0].player.lock().unwrap().play(),
        Err(PlayerError::Backend(_))
    ));
    // A player made afterwards is told at once.
    let late = Element::new(&backend, 1, StreamType::Seekable);
    assert!(matches!(late.events.try_recv(), Ok(PlayerEvent::Error(_))));
    // And each only once.
    assert!(elements[0].events.try_recv().is_err());
}

/// A renderer that panics at its first frame.
#[derive(MallocSizeOf)]
struct PanicScreen;

impl VideoFrameRenderer for PanicScreen {
    fn render(&mut self, _: VideoFrame) {
        panic!("a renderer that panics");
    }
}

#[test]
fn a_reader_that_panics_gives_every_player_an_error() {
    let (to_media, from_media, world, _refusals, _server) = server();
    let backend = remote(to_media, from_media, patient());
    let (sender, events) = mpsc::channel();
    let callback = GenericCallback::new(move |event| {
        let _ = sender.send(event.unwrap());
    })
    .unwrap();
    let _broken = backend.create_player(
        &ClientContextId::build(1, 1),
        StreamType::Seekable,
        callback,
        Some(Arc::new(Mutex::new(PanicScreen))),
        None,
        Box::new(NoGl),
    );
    let other = Element::new(&backend, 2, StreamType::Seekable);
    world.player(1);
    world.player(0).draw(frame(2, 2, 1));

    assert!(matches!(
        events.recv_timeout(PATIENCE),
        Ok(PlayerEvent::Error(_))
    ));
    other.wait_for_error();
    // A player made afterwards is told at once.
    let late = Element::new(&backend, 1, StreamType::Seekable);
    assert!(matches!(late.events.try_recv(), Ok(PlayerEvent::Error(_))));
}

/// Pushes pieces of 1 MiB and returns how many were taken. Every other one is refused because
/// enough waits.
fn push_pieces(element: &Element, pieces: usize) -> usize {
    let mut taken = 0;
    for _ in 0..pieces {
        match element.player.lock().unwrap().push_data(vec![7; MAX_PUSH]) {
            Ok(()) => taken += 1,
            Err(error) => assert_eq!(error, PlayerError::EnoughData),
        }
    }
    taken
}

#[test]
fn what_waits_for_a_player_that_takes_nothing_is_bounded() {
    let (to_media, from_media, world, refusals, _server) = server();
    let backend = remote(to_media, from_media, patient());
    let element = Element::new(&backend, 1, StreamType::Stream);
    let handle = world.player(0);
    handle.full.store(true, Ordering::SeqCst);

    // 100 MiB of a live stream that is paused: what is sent and not answered, and what waits.
    let taken = push_pieces(&element, 100);
    assert_eq!(taken, MAX_PUSHES_IN_FLIGHT + MAX_BACKLOG / MAX_PUSH);
    // No error, of either end.
    assert!(element.events.try_recv().is_err());
    assert_eq!(refusals.count() + backend.refusals().count(), 0);

    // What was taken arrives, and then there is room again.
    handle.full.store(false, Ordering::SeqCst);
    until("the bytes", || {
        handle.received.lock().unwrap().len() == taken * MAX_PUSH
    });
    until("room", || push_pieces(&element, 1) == 1);

    // One piece that is larger than the bound is taken when nothing waits.
    let second = Element::new(&backend, 1, StreamType::Stream);
    let whole = vec![3; MAX_BACKLOG + MAX_PUSH];
    second.player.lock().unwrap().push_data(whole).unwrap();
    let handle = world.player(1);
    until("the large piece", || {
        handle.received.lock().unwrap().len() == MAX_BACKLOG + MAX_PUSH
    });
}

#[test]
fn a_server_that_stops_answering_gives_every_player_an_error() {
    let (to_media, from_media, world, _refusals, _server) = server();
    let timeouts = Timeouts {
        ping_every: Duration::from_millis(50),
        answer_within: Duration::from_millis(500),
    };
    let backend = remote(to_media, from_media, timeouts);
    let elements = [
        Element::new(&backend, 1, StreamType::Seekable),
        Element::new(&backend, 2, StreamType::Seekable),
    ];
    world.player(1);
    // While it answers, nothing happens.
    std::thread::sleep(Duration::from_millis(900));
    assert!(elements[0].events.try_recv().is_err());
    world.player(0).play_takes.store(5000, Ordering::SeqCst);
    let start = Instant::now();
    elements[0].player.lock().unwrap().play().unwrap();
    for element in &elements {
        element.wait_for_error();
    }
    assert!(start.elapsed() < Duration::from_secs(4));
}

#[test]
fn a_client_context_is_muted_suspended_and_resumed() {
    let (to_media, from_media, world, _refusals, _server) = server();
    let backend = remote(to_media, from_media, patient());
    let first = Element::new(&backend, 1, StreamType::Seekable);
    let other = Element::new(&backend, 2, StreamType::Seekable);
    let context = ClientContextId::build(1, 1);
    first.player.lock().unwrap().play().unwrap();
    other.player.lock().unwrap().play().unwrap();
    backend.mute(&context, true);
    backend.suspend(&context);
    assert!(first.player.lock().unwrap().muted() && first.player.lock().unwrap().paused());
    assert!(!other.player.lock().unwrap().muted() && !other.player.lock().unwrap().paused());
    backend.resume(&context);
    assert!(!first.player.lock().unwrap().paused());
    let handle = world.player(0);
    until("the calls", || handle.asked().len() == 5);
    assert_eq!(
        handle.asked(),
        ["download false", "play", "mute true", "pause", "play"]
    );
    assert_eq!(world.player(1).asked(), ["download false", "play"]);
}

#[test]
fn what_the_proxy_refuses_by_itself() {
    let (to_media, from_media, world, refusals, _server) = server();
    let backend = remote(to_media, from_media, patient());
    let live = Element::new(&backend, 1, StreamType::Stream);
    {
        let player = live.player.lock().unwrap();
        assert_eq!(player.seek(1.0), Err(PlayerError::NonSeekableStream));
        assert_eq!(
            player.set_playback_rate(2.0),
            Err(PlayerError::NonSeekableStream)
        );
        assert!(player.set_volume(2.0).is_err());
        assert!(player.set_input_size(u64::MAX).is_err());
        assert_eq!(
            player.set_audio_track(-1, true),
            Err(PlayerError::SetTrackFailed)
        );
        assert_eq!(
            player.set_video_track(-1, true),
            Err(PlayerError::SetTrackFailed)
        );
        assert!(!player.render_use_gl());
    }
    let element = Element::new(&backend, 1, StreamType::Seekable);
    let player = element.player.lock().unwrap();
    assert_eq!(player.seek(f64::NAN), Err(PlayerError::SeekOutOfRange));
    assert_eq!(player.seek(-1.0), Err(PlayerError::SeekOutOfRange));
    assert!(player.set_playback_rate(f64::INFINITY).is_err());
    player.push_data(vec![0]).unwrap();
    element.wait_for("the duration", |event| {
        matches!(event, PlayerEvent::DurationChanged(_))
    });
    assert_eq!(player.seek(11.0), Err(PlayerError::SeekOutOfRange));
    drop(player);
    assert!(world.player(0).asked().len() == 1);
    assert_eq!(refusals.count(), 0);
}

#[test]
fn no_more_players_than_the_limit() {
    let (to_media, from_media, world, refusals, _server) = server();
    let backend = remote(to_media, from_media, patient());
    let mut elements: Vec<_> = (0..MAX_PLAYERS)
        .map(|_| Element::new(&backend, 1, StreamType::Seekable))
        .collect();
    let one_too_many = Element::new(&backend, 1, StreamType::Seekable);
    one_too_many.wait_for_error();
    until("the players", || world.count() == MAX_PLAYERS);
    // One goes, and there is room again.
    elements.pop();
    let next = Element::new(&backend, 1, StreamType::Seekable);
    until("the next player", || world.count() == MAX_PLAYERS + 1);
    assert!(next.events.try_recv().is_err());
    assert_eq!(refusals.count(), 0);
}

#[test]
fn can_play_type_is_answered_from_the_table() {
    let (to_media, from_media, _world, _refusals, _server) = server();
    let backend = remote(to_media, from_media, patient());
    let answer = |media_type| backend.can_play_type(media_type);
    assert_eq!(answer("video/webm"), SupportsMediaType::Maybe);
    assert_eq!(
        answer("video/webm; codecs=\"vp9, avc1.4d\""),
        SupportsMediaType::Probably
    );
    assert_eq!(
        answer("video/webm; codecs=\"vp9, av1\""),
        SupportsMediaType::No
    );
    assert_eq!(answer("video/mp4"), SupportsMediaType::No);
    assert_eq!(answer("nonsense"), SupportsMediaType::No);
    assert!(!backend.supports_webrtc());
}

/// Seeks, and pushes more than is in flight at once, and the end, as soon as `unlock` returns.
fn push_right_after_a_seek(handle: &Handle, element: &Element) {
    element.player.lock().unwrap().seek(5.0).unwrap();
    let lock = match element
        .wait_for("the seek's data", |event| {
            matches!(event, PlayerEvent::SeekData(..))
        })
        .pop()
    {
        Some(PlayerEvent::SeekData(_, lock)) => lock,
        _ => unreachable!(),
    };
    lock.unlock(true);
    let player = element.player.lock().unwrap();
    for _ in 0..10 {
        player.push_data(vec![3; MAX_PUSH]).unwrap();
    }
    player.end_of_stream().unwrap();
    drop(player);
    until("the end", || handle.ended.load(Ordering::SeqCst));
    assert_eq!(handle.received.lock().unwrap().len(), 10 * MAX_PUSH);
}

#[test]
fn what_is_pushed_after_a_seek_waits_until_the_player_has_finished_it() {
    let (to_media, from_media, world, _refusals, _server) = server();
    let backend = remote(to_media, from_media, patient());
    let element = Element::new(&backend, 1, StreamType::Seekable);
    let handle = world.player(0);
    handle.seek_takes.store(50, Ordering::SeqCst);
    push_right_after_a_seek(&handle, &element);
    assert!(!handle.early.load(Ordering::SeqCst));
}

#[test]
fn a_seek_that_the_player_does_not_finish_does_not_hold_the_bytes_for_ever() {
    let (to_media, from_media, world, _refusals, _server) = server();
    let backend = remote(to_media, from_media, patient());
    let element = Element::new(&backend, 1, StreamType::Seekable);
    let handle = world.player(0);
    handle.seek_breaks.store(true, Ordering::SeqCst);
    push_right_after_a_seek(&handle, &element);
}

/// The files of the mappings of this process: where each begins and ends, and its number.
#[cfg(target_os = "linux")]
fn mappings() -> Vec<(usize, usize, u64, String)> {
    std::fs::read_to_string("/proc/self/maps")
        .unwrap()
        .lines()
        .map(|line| {
            let mut words = line.split_whitespace();
            let (start, end) = words.next().unwrap().split_once('-').unwrap();
            let number = words.nth(3).unwrap().parse().unwrap();
            (
                usize::from_str_radix(start, 16).unwrap(),
                usize::from_str_radix(end, 16).unwrap(),
                number,
                words.collect(),
            )
        })
        .collect()
}

/// Looks, while the frame is being drawn, where its pixels lie.
#[cfg(target_os = "linux")]
#[derive(MallocSizeOf)]
struct WhereItLies(#[ignore_malloc_size_of = "a test"] mpsc::Sender<(u64, Vec<u64>)>);

#[cfg(target_os = "linux")]
impl VideoFrameRenderer for WhereItLies {
    fn render(&mut self, frame: VideoFrame) {
        let data = frame.get_data();
        let address = data.as_ptr() as usize;
        let mappings = mappings();
        let own = mappings
            .iter()
            .find(|(start, end, ..)| (*start..*end).contains(&address))
            .unwrap();
        let blocks = mappings
            .iter()
            .filter(|(.., name)| name.contains("memfd:"))
            .map(|(_, _, number, _)| *number)
            .collect();
        self.0.send((own.2, blocks)).unwrap();
    }
}

/// Section 8.7 (B): the frame stays in the content process. What the element is given to draw, and
/// puts into its `ImageUpdate`, is not the file (`st_ino`) that the frame came in.
#[cfg(target_os = "linux")]
#[test]
fn the_frame_that_is_drawn_is_not_in_the_media_process_s_file() {
    let (to_media, from_media, world, _refusals, _server) = server();
    let backend = remote(to_media, from_media, patient());
    let (sender, drawn) = mpsc::channel();
    let callback = GenericCallback::new(|_| {}).unwrap();
    let _player = backend.create_player(
        &ClientContextId::build(1, 1),
        StreamType::Seekable,
        callback,
        Some(Arc::new(Mutex::new(WhereItLies(sender)))),
        None,
        Box::new(NoGl),
    );
    world.player(0).draw(frame(64, 64, 9));
    let (own, blocks) = drawn.recv_timeout(PATIENCE).unwrap();
    assert!(!blocks.is_empty(), "the frame's block should be mapped");
    assert!(!blocks.contains(&own), "file {own} of {blocks:?}");
}
