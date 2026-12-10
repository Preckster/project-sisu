// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The HarfBuzz side: the same case, shaped through `harfbuzz-sys`.

use std::ffi::{CStr, c_char, c_int, c_uint};
use std::ptr;

use harfbuzz_sys::{
    HB_BUFFER_CLUSTER_LEVEL_MONOTONE_CHARACTERS, HB_DIRECTION_LTR, HB_DIRECTION_RTL,
    HB_MEMORY_MODE_READONLY, hb_blob_create, hb_blob_destroy, hb_buffer_add_utf8, hb_buffer_create,
    hb_buffer_destroy, hb_buffer_get_glyph_infos, hb_buffer_get_glyph_positions,
    hb_buffer_set_cluster_level, hb_buffer_set_direction, hb_buffer_set_language,
    hb_buffer_set_script, hb_face_create, hb_face_destroy, hb_face_get_upem,
    hb_feature_from_string, hb_feature_t, hb_font_create, hb_font_destroy, hb_font_set_scale,
    hb_language_from_string, hb_ot_font_set_funcs, hb_script_from_string, hb_shape,
    hb_version_string,
};

use crate::{Case, Dir, Glyph};

pub(crate) fn version() -> String {
    // SAFETY: `hb_version_string` returns a pointer to a static, nul-terminated string.
    unsafe { CStr::from_ptr(hb_version_string()) }
        .to_string_lossy()
        .into_owned()
}

pub(crate) fn shape(case: &Case) -> Vec<Glyph> {
    let data = case.font_data();
    let text = case.text.as_bytes();

    let features: Vec<hb_feature_t> = case
        .features
        .iter()
        .map(|feature| {
            // SAFETY: `hb_feature_t` is plain data, and the all-zero value is valid. It is
            // filled in by `hb_feature_from_string`, which is given a pointer and the length
            // of a live string.
            let mut parsed: hb_feature_t = unsafe { std::mem::zeroed() };
            let parsed_ok = unsafe {
                hb_feature_from_string(
                    feature.as_ptr().cast::<c_char>(),
                    feature.len() as c_int,
                    &mut parsed,
                )
            };
            assert!(
                parsed_ok != 0,
                "{}: HarfBuzz rejects the feature {feature}",
                case.name
            );
            parsed
        })
        .collect();

    // SAFETY: every pointer given to HarfBuzz below is live for the whole call. The blob only
    // borrows `data`, which outlives the face and the font (both destroyed before it is dropped);
    // the glyph arrays belong to the buffer and are read before the buffer is destroyed.
    unsafe {
        let blob = hb_blob_create(
            data.as_ptr().cast::<c_char>(),
            data.len() as c_uint,
            HB_MEMORY_MODE_READONLY,
            ptr::null_mut(),
            None,
        );
        let face = hb_face_create(blob, 0);
        hb_blob_destroy(blob);
        let font = hb_font_create(face);
        hb_ot_font_set_funcs(font);
        let units_per_em = hb_face_get_upem(face) as c_int;
        hb_font_set_scale(font, units_per_em, units_per_em);

        let buffer = hb_buffer_create();
        hb_buffer_set_cluster_level(buffer, HB_BUFFER_CLUSTER_LEVEL_MONOTONE_CHARACTERS);
        hb_buffer_add_utf8(
            buffer,
            text.as_ptr().cast::<c_char>(),
            text.len() as c_int,
            0,
            text.len() as c_int,
        );
        hb_buffer_set_direction(
            buffer,
            match case.direction {
                Dir::Ltr => HB_DIRECTION_LTR,
                Dir::Rtl => HB_DIRECTION_RTL,
            },
        );
        hb_buffer_set_script(
            buffer,
            hb_script_from_string(
                case.script.as_ptr().cast::<c_char>(),
                case.script.len() as c_int,
            ),
        );
        if let Some(language) = case.language {
            hb_buffer_set_language(
                buffer,
                hb_language_from_string(
                    language.as_ptr().cast::<c_char>(),
                    language.len() as c_int,
                ),
            );
        }

        hb_shape(font, buffer, features.as_ptr(), features.len() as c_uint);

        let mut count: c_uint = 0;
        let infos = hb_buffer_get_glyph_infos(buffer, &mut count);
        let mut position_count: c_uint = 0;
        let positions = hb_buffer_get_glyph_positions(buffer, &mut position_count);
        assert_eq!(count, position_count);
        let glyphs = (0..count as usize)
            .map(|index| {
                let info = &*infos.add(index);
                let position = &*positions.add(index);
                Glyph {
                    glyph_id: info.codepoint,
                    cluster: info.cluster,
                    x_advance: position.x_advance,
                    y_advance: position.y_advance,
                    x_offset: position.x_offset,
                    y_offset: position.y_offset,
                }
            })
            .collect();

        hb_buffer_destroy(buffer);
        hb_font_destroy(font);
        hb_face_destroy(face);
        glyphs
    }
}
