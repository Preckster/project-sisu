// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! One way to call five decoders of Zstandard: the C library, and four written in Rust.
//!
//! Each takes a response as the browser's network code does (`components/net/decoder.rs`): the input comes
//! in pieces, the output leaves through a buffer of 8 KiB, and one frame is read. A window over 8 MiB is
//! refused, the limit of RFC 9659 for HTTP.

use std::io::Read;

pub const WINDOW_LOG: u8 = 23;
const OUTPUT: usize = 8192;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Decoder {
    C,
    Mzstd,
    Zrip,
    Ruzstd,
    Structured,
}

pub const CANDIDATES: [Decoder; 4] = [
    Decoder::Mzstd,
    Decoder::Zrip,
    Decoder::Ruzstd,
    Decoder::Structured,
];

impl Decoder {
    pub fn named(name: &str) -> Option<Self> {
        CANDIDATES
            .into_iter()
            .find(|decoder| format!("{decoder:?}").eq_ignore_ascii_case(name))
    }
}

/// What a decoder made of an input.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// The whole frame, and how many bytes of the input it took (0 where the decoder does not say).
    Frame(Vec<u8>, usize),
    Refused(String),
    /// The output passed `max_output`; the decoder was stopped there.
    TooMuch,
}

/// Decodes the first frame of `input`, handed over in pieces of `piece` bytes.
pub fn decode(decoder: Decoder, input: &[u8], piece: usize, max_output: usize) -> Outcome {
    match decoder {
        Decoder::C => {
            let mut context = zstd_safe::DCtx::create();
            context
                .set_parameter(zstd_safe::DParameter::WindowLogMax(WINDOW_LOG.into()))
                .expect("a window limit");
            push(input, piece, max_output, |piece, buffer| {
                let mut from = zstd_safe::InBuffer::around(piece);
                let mut to = zstd_safe::OutBuffer::around(buffer);
                let left = context
                    .decompress_stream(&mut to, &mut from)
                    .map_err(|code| zstd_safe::get_error_name(code).to_owned())?;
                Ok((from.pos, to.pos(), left == 0))
            })
        },
        Decoder::Mzstd => {
            let limits = mzstd::DecodeLimits::DEFAULT
                .with_max_window_log(WINDOW_LOG)
                .expect("a window limit");
            let config = mzstd::DecoderConfig::DEFAULT
                .with_frame_mode(mzstd::FrameMode::Single)
                .with_limits(limits);
            let mut session = mzstd::Decompressor::new(config).into_session();
            push(input, piece, max_output, |piece, buffer| {
                let progress = session
                    .process(piece, buffer, mzstd::DecodeOperation::Process)
                    .map_err(|failure| failure.into_error().to_string())?;
                let finished = matches!(progress.status, mzstd::DecoderStatus::Finished);
                Ok((progress.consumed, progress.produced, finished))
            })
        },
        Decoder::Zrip => {
            let mut decoder = zrip::push::PushDecoder::new().max_window(1 << WINDOW_LOG);
            push(input, piece, max_output, |piece, buffer| {
                let progress = decoder
                    .decode(piece, buffer)
                    .map_err(|error| error.to_string())?;
                let finished = progress.status == zrip::push::Status::Finished;
                Ok((progress.consumed, progress.produced, finished))
            })
        },
        Decoder::Ruzstd => {
            let source = Pieces { input, piece };
            let limit = 1 << WINDOW_LOG;
            match ruzstd::decoding::StreamingDecoder::new_with_max_window_size(source, limit) {
                Err(error) => Outcome::Refused(error.to_string()),
                Ok(mut stream) => {
                    let outcome = pull(&mut stream, max_output);
                    // The crate computes the checksum and leaves the comparison to its caller.
                    let read = stream.decoder.get_checksum_from_data();
                    let computed = stream.decoder.get_calculated_checksum();
                    if matches!(outcome, Outcome::Frame(..)) && read.is_some() && read != computed {
                        return Outcome::Refused("checksum".to_owned());
                    }
                    outcome
                },
            }
        },
        Decoder::Structured => {
            let mut decoder = structured_zstd::decoding::FrameDecoder::new();
            decoder
                .set_max_window_size(1 << WINDOW_LOG)
                .expect("a window limit");
            decoder.set_content_checksum(structured_zstd::decoding::ContentChecksum::Verify);
            let source = Pieces { input, piece };
            let mut stream =
                structured_zstd::decoding::StreamingDecoder::new_with_decoder(source, decoder);
            pull(&mut stream, max_output)
        },
    }
}

/// Drives a decoder that is called with a piece of input and a buffer, and answers how much of each it used
/// and whether the frame has ended.
fn push(
    input: &[u8],
    piece: usize,
    max_output: usize,
    mut step: impl FnMut(&[u8], &mut [u8]) -> Result<(usize, usize, bool), String>,
) -> Outcome {
    let mut buffer = [0; OUTPUT];
    let mut output = Vec::new();
    let mut taken = 0;
    loop {
        let end = input.len().min(taken + piece);
        match step(&input[taken..end], &mut buffer) {
            Err(error) => return Outcome::Refused(error),
            Ok((consumed, produced, finished)) => {
                taken += consumed;
                output.extend_from_slice(&buffer[..produced]);
                if finished {
                    return Outcome::Frame(output, taken);
                }
                if output.len() > max_output {
                    return Outcome::TooMuch;
                }
                if consumed == 0 && produced == 0 {
                    let error = if taken == input.len() {
                        "the input ended inside the frame"
                    } else {
                        "no progress"
                    };
                    return Outcome::Refused(error.to_owned());
                }
            },
        }
    }
}

/// Drives a decoder that reads its input itself.
fn pull(stream: &mut impl Read, max_output: usize) -> Outcome {
    let mut buffer = [0; OUTPUT];
    let mut output = Vec::new();
    loop {
        match stream.read(&mut buffer) {
            Err(error) => return Outcome::Refused(error.to_string()),
            Ok(0) => return Outcome::Frame(output, 0),
            Ok(read) => output.extend_from_slice(&buffer[..read]),
        }
        if output.len() > max_output {
            return Outcome::TooMuch;
        }
    }
}

struct Pieces<'a> {
    input: &'a [u8],
    piece: usize,
}

impl Read for Pieces<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let length = buffer.len().min(self.piece).min(self.input.len());
        let (now, later) = self.input.split_at(length);
        buffer[..length].copy_from_slice(now);
        self.input = later;
        Ok(length)
    }
}

/// How a candidate's answer to an input compares with the C library's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    Same,
    /// The C library refuses the input and the candidate takes it.
    TakesMore,
    /// The C library takes the input and the candidate refuses it.
    TakesLess,
    /// Both take it, and the output differs.
    OtherOutput,
}

/// Decodes a hostile input with the C library and with a candidate.
pub fn compare(candidate: Decoder, input: &[u8], piece: usize) -> Verdict {
    const MOST: usize = 16 << 20;
    // A skippable frame has no content, and the crates differ in whether it counts as a frame.
    let magic = input
        .first_chunk()
        .map(|bytes: &[u8; 4]| u32::from_le_bytes(*bytes));
    if magic.is_some_and(|magic| magic & 0xffff_fff0 == 0x184d_2a50) {
        return Verdict::Same;
    }
    match decode(Decoder::C, input, piece, MOST) {
        Outcome::Frame(expected, taken) => {
            // Only the frame itself: some of the crates go on to the next one.
            match decode(candidate, &input[..taken], piece, MOST) {
                Outcome::Frame(output, _) if output == expected => Verdict::Same,
                Outcome::Frame(..) | Outcome::TooMuch => Verdict::OtherOutput,
                Outcome::Refused(_) => Verdict::TakesLess,
            }
        },
        Outcome::Refused(_) => match decode(candidate, input, piece, MOST) {
            Outcome::Frame(..) => Verdict::TakesMore,
            Outcome::Refused(_) | Outcome::TooMuch => Verdict::Same,
        },
        Outcome::TooMuch => {
            decode(candidate, input, piece, MOST);
            Verdict::Same
        },
    }
}
