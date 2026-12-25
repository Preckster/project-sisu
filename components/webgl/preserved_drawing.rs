// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The drawing of a context that asked for `preserveDrawingBuffer`, kept over a swap of buffers
//! (issue #1549).
//!
//! The swap chain gives the context another surface to draw into. The drawing is copied into
//! buffers of our own before the swap and into the new surface after it. Surfman's own copy
//! (`PreserveBuffer::Yes`) reads the old surface after the swap, by that surface's framebuffer. A
//! surface of ANGLE (Windows) has none, so there it copies framebuffer 0 onto itself, which GL
//! refuses.
//!
//! The page's `readBuffer` and `drawBuffers` are state of a surface's framebuffer. The new surface
//! may be one that was used before, with an older choice, so the page's is carried over too.
//!
//! The thread clears every new surface before the drawing is put back, because its memory may hold
//! an older frame, or something that is not the page's. A copy that fails is logged, and what it
//! would have kept is cleared. Nothing here may panic: the thread serves every page.

#![allow(unsafe_code)]

use euclid::default::Size2D;
use glow::{self as gl, Context as Gl, HasContext};
use log::warn;

const COLORS: u32 = gl::COLOR_BUFFER_BIT;
const DEPTH_AND_STENCIL: u32 = gl::DEPTH_BUFFER_BIT | gl::STENCIL_BUFFER_BIT;

/// A framebuffer of the context's own, as large as its drawing buffer. Its objects end with the
/// context.
pub(crate) struct HeldDrawing {
    framebuffer: gl::Framebuffer,
    color: gl::Renderbuffer,
    depth_stencil: gl::Renderbuffer,
    size: Size2D<i32>,
    /// The buffers that were copied from the surface that was held. The others hold an older
    /// drawing, or memory that was never written.
    copied: u32,
    /// The page's `readBuffer` and `drawBuffers` of the surface that was held.
    read_buffer: u32,
    draw_buffer: u32,
}

impl HeldDrawing {
    /// Copy the drawing in `surface`, the framebuffer of the context's surface, into `held`,
    /// which is made anew if it has not the size, and is none if it cannot be made.
    pub(crate) fn hold(
        held: &mut Option<HeldDrawing>,
        gl: &Gl,
        surface: Option<gl::Framebuffer>,
        size: Size2D<i32>,
    ) {
        if held.as_ref().is_none_or(|held| held.size != size) {
            if let Some(old) = held.take() {
                old.delete(gl);
            }
            *held = HeldDrawing::new(gl, size);
        }
        let Some(held) = held else {
            return;
        };
        let (copied, read_buffer) =
            with_surface_color(gl, gl::READ_FRAMEBUFFER, surface, None, || unsafe {
                gl.bind_framebuffer(gl::DRAW_FRAMEBUFFER, Some(held.framebuffer));
                copy(gl, size, COLORS | DEPTH_AND_STENCIL)
            });
        held.copied = copied;
        held.read_buffer = read_buffer;
        unsafe {
            gl.bind_framebuffer(gl::DRAW_FRAMEBUFFER, surface);
            held.draw_buffer = gl.get_parameter_i32(gl::DRAW_BUFFER0) as u32;
        }
    }

    /// Copy what is held of the drawing into `surface`, the framebuffer of the context's new
    /// surface, and give it the page's `readBuffer` and `drawBuffers`. The surface has been
    /// cleared.
    pub(crate) fn put_back(&self, gl: &Gl, surface: Option<gl::Framebuffer>) {
        with_surface_color(
            gl,
            gl::DRAW_FRAMEBUFFER,
            surface,
            Some(self.draw_buffer),
            || unsafe {
                gl.bind_framebuffer(gl::READ_FRAMEBUFFER, Some(self.framebuffer));
                copy(gl, self.size, self.copied)
            },
        );
        unsafe {
            gl.bind_framebuffer(gl::READ_FRAMEBUFFER, surface);
            gl.read_buffer(self.read_buffer);
        }
    }

    /// The buffers have the formats of a surface's: the context of every surface is made with
    /// alpha, depth and stencil. The caller puts the page's renderbuffer back.
    fn new(gl: &Gl, size: Size2D<i32>) -> Option<HeldDrawing> {
        unsafe {
            let held = HeldDrawing {
                framebuffer: gl.create_framebuffer().ok()?,
                color: gl.create_renderbuffer().ok()?,
                depth_stencil: gl.create_renderbuffer().ok()?,
                size,
                copied: 0,
                read_buffer: gl::NONE,
                draw_buffer: gl::NONE,
            };
            gl.bind_framebuffer(gl::FRAMEBUFFER, Some(held.framebuffer));
            for (renderbuffer, format, attachment) in [
                (held.color, gl::RGBA8, gl::COLOR_ATTACHMENT0),
                (
                    held.depth_stencil,
                    gl::DEPTH24_STENCIL8,
                    gl::DEPTH_STENCIL_ATTACHMENT,
                ),
            ] {
                gl.bind_renderbuffer(gl::RENDERBUFFER, Some(renderbuffer));
                gl.renderbuffer_storage(gl::RENDERBUFFER, format, size.width, size.height);
                gl.framebuffer_renderbuffer(
                    gl::FRAMEBUFFER,
                    attachment,
                    gl::RENDERBUFFER,
                    Some(renderbuffer),
                );
            }
            let status = gl.check_framebuffer_status(gl::FRAMEBUFFER);
            let error = take_error(gl);
            if status != gl::FRAMEBUFFER_COMPLETE || error.is_some() {
                warn!("No buffers to keep a drawing in: status {status:#x}, error {error:?}");
                held.delete(gl);
                return None;
            }
            Some(held)
        }
    }

    fn delete(self, gl: &Gl) {
        unsafe {
            gl.delete_framebuffer(self.framebuffer);
            gl.delete_renderbuffer(self.color);
            gl.delete_renderbuffer(self.depth_stencil);
        }
    }
}

/// Bind `surface` to `target` and call `run` with the surface's colour buffer chosen: a page may
/// have set `readBuffer` or `drawBuffers` to `NONE`. Afterwards the choice is `after`, or what it
/// was before. Returns what `run` returned and what the choice was before.
pub(crate) fn with_surface_color<T>(
    gl: &Gl,
    target: u32,
    surface: Option<gl::Framebuffer>,
    after: Option<u32>,
    run: impl FnOnce() -> T,
) -> (T, u32) {
    let color = match surface {
        Some(_) => gl::COLOR_ATTACHMENT0,
        None => gl::BACK,
    };
    let reads = target == gl::READ_FRAMEBUFFER;
    unsafe {
        gl.bind_framebuffer(target, surface);
        let chosen = gl.get_parameter_i32(if reads {
            gl::READ_BUFFER
        } else {
            gl::DRAW_BUFFER0
        }) as u32;
        let choose = |buffer| {
            if reads {
                gl.read_buffer(buffer);
            } else {
                gl.draw_buffers(&[buffer]);
            }
        };
        choose(color);
        let result = run();
        gl.bind_framebuffer(target, surface);
        choose(after.unwrap_or(chosen));
        (result, chosen)
    }
}

/// Copy the buffers in `wanted`, whole, from the read framebuffer to the draw framebuffer. Returns
/// those that were copied.
fn copy(gl: &Gl, size: Size2D<i32>, wanted: u32) -> u32 {
    unsafe {
        // The page's scissor box would cut the copy.
        let scissor = gl.is_enabled(gl::SCISSOR_TEST);
        gl.disable(gl::SCISSOR_TEST);
        // The colours by themselves: they are not lost if the other buffers cannot be copied.
        let mut copied = 0;
        for mask in [COLORS, DEPTH_AND_STENCIL] {
            if wanted & mask == 0 {
                continue;
            }
            gl.blit_framebuffer(
                0,
                0,
                size.width,
                size.height,
                0,
                0,
                size.width,
                size.height,
                mask,
                gl::NEAREST,
            );
            if let Some(error) = take_error(gl) {
                warn!("A drawing buffer was not preserved: GL error {error:#x} for {mask:#x}");
            } else {
                copied |= mask;
            }
        }
        if scissor {
            gl.enable(gl::SCISSOR_TEST);
        }
        copied
    }
}

/// The first pending GL error, with the others taken off too. The number of turns is bounded: a
/// lost context may give an error for ever.
fn take_error(gl: &Gl) -> Option<u32> {
    let first = unsafe { gl.get_error() };
    if first == gl::NO_ERROR {
        return None;
    }
    for _ in 0..8 {
        if unsafe { gl.get_error() } == gl::NO_ERROR {
            break;
        }
    }
    Some(first)
}
