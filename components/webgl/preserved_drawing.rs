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
//! A copy that fails is logged, and the drawing of that canvas is lost. Nothing here may panic:
//! the thread serves every page.

#![allow(unsafe_code)]

use std::num::NonZeroU32;

use euclid::default::Size2D;
use glow::{self as gl, Context as Gl, HasContext};
use log::warn;

/// A framebuffer of the context's own, as large as its drawing buffer. Its objects end with the
/// context.
pub(crate) struct HeldDrawing {
    framebuffer: gl::Framebuffer,
    color: gl::Renderbuffer,
    depth_stencil: gl::Renderbuffer,
    size: Size2D<i32>,
}

impl HeldDrawing {
    /// Copy the drawing in `surface`, the framebuffer of the context's surface, into `held`,
    /// which is made anew if it has not the size. False if the drawing is not held.
    pub(crate) fn hold(
        held: &mut Option<HeldDrawing>,
        gl: &Gl,
        surface: Option<gl::Framebuffer>,
        size: Size2D<i32>,
    ) -> bool {
        if held.as_ref().is_none_or(|held| held.size != size) {
            if let Some(old) = held.take() {
                old.delete(gl);
            }
            *held = HeldDrawing::new(gl, size);
        }
        let Some(held) = held else {
            return false;
        };
        with_surface_color(gl, gl::READ_FRAMEBUFFER, surface, || unsafe {
            gl.bind_framebuffer(gl::DRAW_FRAMEBUFFER, Some(held.framebuffer));
            copy(gl, size)
        })
    }

    /// Copy the held drawing into `surface`, the framebuffer of the context's new surface.
    pub(crate) fn put_back(&self, gl: &Gl, surface: Option<gl::Framebuffer>) {
        with_surface_color(gl, gl::DRAW_FRAMEBUFFER, surface, || unsafe {
            gl.bind_framebuffer(gl::READ_FRAMEBUFFER, Some(self.framebuffer));
            copy(gl, self.size)
        });
    }

    /// The buffers have the formats of a surface's: the context of every surface is made with
    /// alpha, depth and stencil.
    fn new(gl: &Gl, size: Size2D<i32>) -> Option<HeldDrawing> {
        unsafe {
            // The page's own binding, which is put back.
            let bound = NonZeroU32::new(gl.get_parameter_i32(gl::RENDERBUFFER_BINDING) as u32)
                .map(gl::NativeRenderbuffer);
            let held = HeldDrawing {
                framebuffer: gl.create_framebuffer().ok()?,
                color: gl.create_renderbuffer().ok()?,
                depth_stencil: gl.create_renderbuffer().ok()?,
                size,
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
            gl.bind_renderbuffer(gl::RENDERBUFFER, bound);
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

/// Bind `surface` to `target` and run `copy` with the surface's colour buffer chosen: a page may
/// have set `readBuffer` or `drawBuffers` to `NONE`, which is put back afterwards.
fn with_surface_color<T>(
    gl: &Gl,
    target: u32,
    surface: Option<gl::Framebuffer>,
    copy: impl FnOnce() -> T,
) -> T {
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
        let result = copy();
        gl.bind_framebuffer(target, surface);
        choose(chosen);
        result
    }
}

/// Copy the whole of the read framebuffer to the draw framebuffer. False if the colours were not
/// copied.
fn copy(gl: &Gl, size: Size2D<i32>) -> bool {
    unsafe {
        // The page's scissor box would cut the copy.
        let scissor = gl.is_enabled(gl::SCISSOR_TEST);
        gl.disable(gl::SCISSOR_TEST);
        // The colours by themselves: they are not lost if the other buffers cannot be copied.
        let mut colors_copied = true;
        for mask in [
            gl::COLOR_BUFFER_BIT,
            gl::DEPTH_BUFFER_BIT | gl::STENCIL_BUFFER_BIT,
        ] {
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
                colors_copied &= mask != gl::COLOR_BUFFER_BIT;
            }
        }
        if scissor {
            gl.enable(gl::SCISSOR_TEST);
        }
        colors_copied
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
