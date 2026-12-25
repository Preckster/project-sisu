<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 36, round 1 (#400, slice 4: ranges, rectangles and uploads that the process names)

Part of [The first process checks what a content process asks for](../process-broker.md). The numbers of sections and of rows F are those of that page.

Each new rule was taken out alone, or put back as it was (`as i32`, an index, an unchecked sum), and the tests of its crate run (`mutate13.py`, 22 changes; the second run re-ran the six that the first had not caught or had not found). 18 are caught; four are equivalent and no test can tell them from the rule.

| Piece changed | Caught by |
| --- | --- |
| 36: `GetBufferSubData` casts the offset, the length, or both, to `i32` again (3 pieces); the slice is as long as the process said and not as long as what GL mapped | `check_36_a_range_of_a_buffer_that_it_does_not_have_is_answered_empty` (offset and length pairs that do not fit an `i32`, on a GL context) |
| 36: an unmultiply of data that is no image asserts; the image's length is not looked at; the length of premultiplied data is not looked at; the 16-bit and luminance-alpha premultiply read pairs with `chunks_mut` again (5 pieces) | `check_36_an_upload_that_the_preparation_does_not_have_is_refused` |
| 36: a (format, type) pair that the image conversion lacks is unreachable; the alignment of a flip is not looked at; the flip reads rows by index (3 pieces) | the same |
| 36: a flip of a row of no bytes is looped over (an empty image is not special) | the same. It survived the first run (the result is the same; only a loop of `height` rows is lost), so the test now makes the call on a thread and waits 5 seconds for the answer |
| 36: `GetImageData` and the source of `DrawImageInOther` read a rectangle that sticks out in x; in y; an empty rectangle; add without a check; accept a far edge one past the canvas (5 pieces) | `check_36_a_read_of_a_rectangle_that_is_not_inside_the_canvas_is_answered_empty` (`components/canvas/canvas_paint_thread.rs`). The y piece was not found by its pattern in the first run and was run again |

Three changes, of three kinds, are equivalent:

- The image's pixel format is not looked at before the conversion. An image of another format is refused later, by `image_to_tex_image_data`, with the same answer.
- The flip's start of a row (`flipped_y * stride`) and the row's size (`width * cpp`) multiplied with `wrapping_mul`. The width and the height are `u32` and `cpp` is at most 16, so neither product reaches `usize::MAX` on a 64-bit target.
- The end of a row (`start + row`) added with `wrapping_add`. A sum that wrapped gives an end before the start, and `get(start..end)` answers `None` for that range, which is the refusal.

With nothing changed the tests of `servo-webgl` and `servo-canvas` pass, ten runs of the thread tests pass, clippy `--deny warnings` for `servo-canvas-traits`, `servo-webgl` and `servo-canvas` is clean, and the smoke test passes in all three modes.
