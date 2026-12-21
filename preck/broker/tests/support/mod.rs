// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the tests of the WebGL thread (checks 34) share: the values that a WebGL thread answers
//! with, which have too many fields to write twice.

#![allow(dead_code)]

use std::time::Duration;

use servo_canvas_traits::webgl::{GLContextAttributes, GLLimits, WebGLCommandBacktrace};

pub fn backtrace() -> WebGLCommandBacktrace {
    WebGLCommandBacktrace {}
}

pub fn limits() -> GLLimits {
    GLLimits {
        max_vertex_attribs: 16,
        max_tex_size: 4096,
        max_3d_tex_size: 256,
        max_cube_map_tex_size: 4096,
        max_combined_texture_image_units: 32,
        max_fragment_uniform_vectors: 221,
        max_renderbuffer_size: 4096,
        max_texture_image_units: 16,
        max_varying_vectors: 15,
        max_vertex_texture_image_units: 16,
        max_vertex_uniform_vectors: 221,
        max_client_wait_timeout_webgl: Duration::ZERO,
        max_transform_feedback_separate_attribs: 4,
        max_vertex_output_vectors: 16,
        max_fragment_input_vectors: 15,
        max_draw_buffers: 4,
        max_color_attachments: 4,
        max_uniform_buffer_bindings: 24,
        min_program_texel_offset: -8,
        max_program_texel_offset: 7,
        max_uniform_block_size: 16384,
        max_combined_uniform_blocks: 24,
        max_combined_vertex_uniform_components: 0,
        max_combined_fragment_uniform_components: 0,
        max_vertex_uniform_blocks: 12,
        max_vertex_uniform_components: 1024,
        max_fragment_uniform_blocks: 12,
        max_fragment_uniform_components: 1024,
        max_3d_texture_size: 256,
        max_array_texture_layers: 256,
        uniform_buffer_offset_alignment: 256,
        max_element_index: 0,
        max_elements_indices: 0,
        max_elements_vertices: 0,
        max_fragment_input_components: 60,
        max_samples: 4,
        max_server_wait_timeout: Duration::ZERO,
        max_texture_lod_bias: 2.0,
        max_varying_components: 60,
        max_vertex_output_components: 64,
    }
}

pub fn attributes() -> GLContextAttributes {
    GLContextAttributes {
        alpha: true,
        depth: true,
        stencil: false,
        antialias: false,
        premultiplied_alpha: true,
        preserve_drawing_buffer: false,
    }
}
