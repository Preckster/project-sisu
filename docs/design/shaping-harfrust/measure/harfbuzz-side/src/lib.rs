// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The HarfBuzz side of `preck-shaping-check`: the same case, shaped through `harfbuzz-sys`.
//!
//! This crate is outside the browser's workspace, so that no HarfBuzz is built with the browser
//! (`docs/design/shaping-harfrust.md`, step 5). It is a measuring tool.

#![allow(unsafe_code)]

use std::ffi::{CStr, c_char, c_int, c_uint};
use std::ptr;

use harfbuzz_sys::{
    HB_BUFFER_CLUSTER_LEVEL_MONOTONE_CHARACTERS, HB_DIRECTION_LTR, HB_DIRECTION_RTL,
    HB_MEMORY_MODE_READONLY, hb_blob_create, hb_blob_destroy, hb_buffer_add_utf8, hb_buffer_create,
    hb_buffer_destroy, hb_buffer_get_glyph_infos, hb_buffer_get_glyph_positions,
    hb_buffer_set_cluster_level, hb_buffer_set_direction, hb_buffer_set_language,
    hb_buffer_set_script, hb_face_create, hb_face_destroy, hb_face_get_upem, hb_face_t,
    hb_feature_from_string, hb_feature_t, hb_font_create, hb_font_destroy, hb_font_set_scale,
    hb_font_t, hb_language_from_string, hb_language_t, hb_ot_font_set_funcs, hb_script_from_string,
    hb_script_t, hb_segment_properties_t, hb_shape, hb_shape_plan_create, hb_shape_plan_destroy,
    hb_version_string,
};
use preck_shaping_check::bench::{SCALE, Workload};
use preck_shaping_check::{Case, Dir, Glyph};

pub fn harfbuzz_version() -> String {
    // SAFETY: `hb_version_string` returns a pointer to a static, nul-terminated string.
    unsafe { CStr::from_ptr(hb_version_string()) }
        .to_string_lossy()
        .into_owned()
}

pub fn shape_with_harfbuzz(case: &Case) -> Vec<Glyph> {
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

/// HarfBuzz, prepared as Servo's adapter prepares it: the face and the font are made once, and
/// every call makes a buffer and shapes. HarfBuzz keeps the shape plan with the face.
pub struct HarfbuzzShaper {
    face: *mut hb_face_t,
    font: *mut hb_font_t,
    features: Vec<hb_feature_t>,
    rtl: bool,
    script: hb_script_t,
    language: Option<hb_language_t>,
}

impl HarfbuzzShaper {
    /// Makes the face and the font from `data` for `workload`. This is the cost of the first call.
    pub fn new(workload: &Workload, data: &'static [u8]) -> Self {
        let features: Vec<hb_feature_t> = workload
            .features
            .iter()
            .map(|feature| {
                // SAFETY: as in `shape` above.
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
                    workload.name
                );
                parsed
            })
            .collect();
        // SAFETY: the blob borrows `data`, which lives for the whole program.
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
            hb_font_set_scale(font, SCALE, SCALE);
            Self {
                face,
                font,
                features,
                rtl: matches!(workload.direction, Dir::Rtl),
                script: hb_script_from_string(
                    workload.script.as_ptr().cast::<c_char>(),
                    workload.script.len() as c_int,
                ),
                language: workload.language.map(|language| {
                    hb_language_from_string(
                        language.as_ptr().cast::<c_char>(),
                        language.len() as c_int,
                    )
                }),
            }
        }
    }

    /// Makes the shape plan again, for the speed of that part alone. Returns 1.
    pub fn make_plan(&self) -> usize {
        // SAFETY: the face and the features are live; the properties are plain data.
        unsafe {
            let mut properties: hb_segment_properties_t = std::mem::zeroed();
            properties.direction = if self.rtl {
                HB_DIRECTION_RTL
            } else {
                HB_DIRECTION_LTR
            };
            properties.script = self.script;
            properties.language = self.language.unwrap_or(ptr::null());
            let plan = hb_shape_plan_create(
                self.face,
                &properties,
                self.features.as_ptr(),
                self.features.len() as c_uint,
                ptr::null(),
            );
            std::hint::black_box(plan);
            hb_shape_plan_destroy(plan);
        }
        1
    }

    /// Shapes `text` and returns the number of glyphs. The advances are summed too, so that the
    /// positions are read as Servo reads them.
    pub fn shape(&self, text: &str) -> usize {
        // SAFETY: the pointers are live for the whole call; the glyph arrays belong to the buffer
        // and are read before it is destroyed.
        unsafe {
            let buffer = hb_buffer_create();
            hb_buffer_set_cluster_level(buffer, HB_BUFFER_CLUSTER_LEVEL_MONOTONE_CHARACTERS);
            hb_buffer_set_direction(
                buffer,
                if self.rtl {
                    HB_DIRECTION_RTL
                } else {
                    HB_DIRECTION_LTR
                },
            );
            hb_buffer_set_script(buffer, self.script);
            hb_buffer_add_utf8(
                buffer,
                text.as_ptr().cast::<c_char>(),
                text.len() as c_int,
                0,
                text.len() as c_int,
            );
            if let Some(language) = self.language {
                hb_buffer_set_language(buffer, language);
            }
            hb_shape(
                self.font,
                buffer,
                self.features.as_ptr(),
                self.features.len() as c_uint,
            );
            let mut count: c_uint = 0;
            hb_buffer_get_glyph_infos(buffer, &mut count);
            let mut position_count: c_uint = 0;
            let positions = hb_buffer_get_glyph_positions(buffer, &mut position_count);
            let advance: i64 = (0..position_count as usize)
                .map(|index| i64::from((*positions.add(index)).x_advance))
                .sum();
            std::hint::black_box(advance);
            hb_buffer_destroy(buffer);
            count as usize
        }
    }
}

impl Drop for HarfbuzzShaper {
    fn drop(&mut self) {
        // SAFETY: both were made in `new` and are destroyed once.
        unsafe {
            hb_font_destroy(self.font);
            hb_face_destroy(self.face);
        }
    }
}
