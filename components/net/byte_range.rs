// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The one parser of the `Range` request header, for the HTTP cache and for the loads of
//! files and blobs. The two differ in what may stand around a range, not in the range itself.

use http::{HeaderMap, header};

/// The one byte range that a request asks for.
/// <https://httpwg.org/specs/rfc9110.html#range.specifiers>
#[derive(Clone, Copy, Debug)]
pub(crate) enum ByteRange {
    /// `first-` or `first-last`.
    From { first: u64, last: Option<u64> },
    /// `-length`: that many bytes, counted from the end.
    Suffix { length: u64 },
}

impl ByteRange {
    /// Reads the `Range` header as a server may (RFC 9110). `None` for what the cache leaves to
    /// the server: several ranges, another unit than bytes, or a value that is not well formed.
    pub(crate) fn requested(headers: &HeaderMap) -> Option<Self> {
        let value = only_value(headers)?;
        let (unit, set) = value.split_once('=')?;
        if !unit.eq_ignore_ascii_case("bytes") {
            return None;
        }
        // Empty elements of a list are to be ignored.
        let mut specs = set
            .split(',')
            .map(|spec| spec.trim_matches(TAB_OR_SPACE))
            .filter(|spec| !spec.is_empty());
        let spec = specs.next()?;
        if specs.next().is_some() {
            return None;
        }

        let (first, last) = spec.split_once('-')?;
        Self::from_positions(first, last)
    }

    /// Reads the `Range` header of a request for a URL that the browser answers itself.
    /// `None` is the standard's failure, which is a network error.
    /// <https://fetch.spec.whatwg.org/#simple-range-header-value>
    pub(crate) fn of_local_request(headers: &HeaderMap) -> Option<Self> {
        let set = only_value(headers)?
            .strip_prefix("bytes")?
            .trim_start_matches(TAB_OR_SPACE)
            .strip_prefix('=')?;
        let (first, last) = set.split_once('-')?;
        Self::from_positions(
            first.trim_matches(TAB_OR_SPACE),
            last.trim_start_matches(TAB_OR_SPACE),
        )
    }

    /// The range written as `first-last`, where one of the two may be empty.
    fn from_positions(first: &str, last: &str) -> Option<Self> {
        if first.is_empty() {
            return Some(Self::Suffix {
                length: byte_position(last)?,
            });
        }
        let first = byte_position(first)?;
        let last = if last.is_empty() {
            None
        } else {
            Some(byte_position(last)?)
        };
        if last.is_some_and(|last| last < first) {
            return None;
        }
        Some(Self::From { first, last })
    }

    /// The first and the last byte of the range in a representation of `total` bytes,
    /// or `None` if it cannot be satisfied.
    pub(crate) fn within(self, total: u64) -> Option<(u64, u64)> {
        let end = total.checked_sub(1)?;
        match self {
            Self::From { first, last } => {
                (first <= end).then(|| (first, last.map_or(end, |last| last.min(end))))
            },
            Self::Suffix { length } => (length > 0).then(|| (total - length.min(total), end)),
        }
    }
}

const TAB_OR_SPACE: [char; 2] = [' ', '\t'];

/// The value of the `Range` header, if there is exactly one.
fn only_value(headers: &HeaderMap) -> Option<&str> {
    let mut values = headers.get_all(header::RANGE).iter();
    let value = values.next()?.to_str().ok()?;
    values.next().is_none().then_some(value)
}

/// `1*DIGIT`. A number too large to hold is beyond the end of anything, as `u64::MAX` is.
fn byte_position(digits: &str) -> Option<u64> {
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some(digits.parse().unwrap_or(u64::MAX))
}
