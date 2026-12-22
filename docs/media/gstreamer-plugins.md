<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# GStreamer does not use the network

The engine fetches the bytes of media itself and hands them to GStreamer (`servosrc`, or `appsrc` for Web Audio). A request that GStreamer made by itself would pass neither the engine's proxy, nor its cookies, request interception or content blocking (issue #569).

So when the media back end starts, **every plugin that is not on a list is removed from GStreamer's registry**: [`allowed_plugins.rs`](../../components/media/backends/gstreamer/allowed_plugins.rs). A plugin that a system has, or that a later GStreamer adds, is not on it until somebody has read what is in it. Among those that go are the HLS, DASH and Smooth Streaming demuxers, `soup`, `curl`, `neon`, RTSP, RTMP, SRT, RIST, RFB, SDP, UDP, TCP and `gio` (which reaches servers through GVfs).

## Why those that stay cannot connect

| Kind | Plugins | Why it opens no connection |
| --- | --- | --- |
| Plumbing and playing | `staticelements`, `coreelements`, `app`, `playback`, `proxy`, `typefindfunctions` | Moves data between elements. Its sources are the application (`appsrc`), a `data:` address, a file or a file descriptor. `playbin` and `uridecodebin` can only use the sources that are registered |
| Containers, tags, parsers | `aiff`, `apetag`, `asf`, `audioparsers`, `auparse`, `avi`, `flv`, `icydemux`, `id3demux`, `id3tag`, `isomp4`, `matroska`, `mpegpsdemux`, `mpegtsdemux`, `ogg`, `subparse`, `videoparsersbad`, `wavparse` | Reads only what comes in on its input pad |
| Repacking | `rtp`, four elements of it: `rtpopuspay`, `rtpvp8pay`, `rtpopusdepay`, `rtpvp8depay` | Playing a `MediaStream` in an audio or video element needs them (Opus and VP8 are packed into RTP packets and unpacked again inside the browser). They rewrite the bytes that pass through them and have no address. The elements that send or receive RTP are not kept |
| Codecs | `a52dec`, `adpcmdec`, `alaw`, `amrnb`, `amrwbdec`, `aom`, `dav1d`, `de265`, `faad`, `flac`, `jpeg`, `libav`, `mpeg2dec`, `mpg123`, `mulaw`, `nvcodec`, `openh264`, `opus`, `opusparse`, `speex`, `theora`, `v4l2codecs`, `vorbis`, `vpx`, `wavpack` | Turns bytes into pictures and sound |
| Processing | `audiobuffersplit`, `audioconvert`, `audiofx`, `audiomixer`, `audiorate`, `audioresample`, `deinterlace`, `interleave`, `opengl`, `videoconvert`, `videoconvertscale`, `videocrop`, `videofilter`, `videorate`, `videoscale`, `volume` | Works on decoded pictures and sound |
| Devices | `alsa`, `applemedia`, `audiotestsrc`, `autodetect`, `directsound`, `oss4`, `ossaudio`, `osxaudio`, `osxvideo`, `pipewire`, `pulseaudio`, `video4linux2`, `videotestsrc`, `wasapi`, `wasapi2` | Talks to this computer's cameras, microphones and sound server. A person can point their sound server's client at another machine; that is their system's setting, and no page can choose it |

Single elements go from plugins that stay: of `libav` only the decoders (`avdec_*`) are kept, because it also has muxers that connect (`avmux_rtsp`, `avmux_sap`), of `rtp` only the four above are kept, and otherwise any element whose class says `Network` is removed (RTP depayloaders, an RTSP extension).

GStreamer reads a plugin's library at the first use of one of its elements, and the library then registers all its elements again. So a plugin that loses single elements is loaded at the start, before they are taken out.

The tests in `allowed_plugins.rs` walk the registry after the start and fail on an address scheme that leaves the computer or on a network element. [`etc/ci/check_media_network.py`](../../etc/ci/check_media_network.py) runs the browser with an HLS address and fails if anything but the engine fetches.

## What is shipped

The builds for Windows and macOS carry only plugins that are on the list: they are named in [`components/servo/gstreamer_plugin_lists/`](../../components/servo/gstreamer_plugin_lists/), and a test in `allowed_plugins.rs` fails if one of them would be removed at the start. The Windows libraries that go with them are listed in [`python/servo/gstreamer.py`](../../python/servo/gstreamer.py); that list is kept by hand, and no test compares it with what the plugins need. Linux uses the system's GStreamer, so there the list only decides what stays loaded.

Android's own plugins, `androidmedia` and `opensles`, are not on the list. Android builds do not use GStreamer today (they have no media back end). Before they do, these two have to be read and added, or the start would remove them.

## What no longer works

- **HLS (`.m3u8`) and DASH (`.mpd`) addresses do not play directly.** `canPlayType` answers `""` for the HLS types. Sites that give a video element an HLS address and count on the browser to play it are affected: typically live streams, and some news and broadcast sites that have no other source for a browser that says it plays HLS, as Safari does. A site that plays HLS or DASH with a script needs Media Source Extensions, which the browser does not have, so it did not work before either. Which particular sites are touched has not been surveyed.
- **WebRTC.** `webrtcbin` needs `libnice`, which opens connections. `new RTCPeerConnection` throws `NotSupportedError`. It is only there at all with the preference `dom_webrtc_enabled`, which is off.

Published builds are made without GStreamer and are not affected.
