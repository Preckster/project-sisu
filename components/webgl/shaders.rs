// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Which shader sources reach the graphics driver (#1158, #1216,
//! `docs/design/process-broker/1216-shaders-translated-by-the-thread.md`).
//!
//! The sender of a shader is a content process. So the thread takes the page's own source, and
//! only what ANGLE makes of it here goes to the driver.

use glow::NativeShader;
use rustc_hash::FxHashMap;
use servo_canvas_traits::shader_translation::ShaderTarget;
use servo_canvas_traits::webgl::{
    GLLimits, GlType, ShaderExtensions, WebGLSLVersion, WebGLVersion,
};

/// So many shaders are kept in mind before GL is asked which ones are gone.
const LEAST_KEPT: usize = 64;

/// The shaders of one context, and what they are translated for. Nothing of this is asked of the
/// content process.
#[derive(Debug)]
pub(crate) struct Shaders {
    webgl_version: WebGLVersion,
    api_type: GlType,
    glsl_version: WebGLSLVersion,
    limits: GLLimits,
    /// `VERTEX_SHADER` or `FRAGMENT_SHADER`, for each shader that the thread made.
    kinds: FxHashMap<NativeShader, u32>,
    /// With so many of them, the thread asks GL which ones are gone.
    look_again_at: usize,
}

impl Default for Shaders {
    fn default() -> Shaders {
        Shaders::new(
            WebGLVersion::WebGL1,
            GlType::Gl,
            WebGLSLVersion { major: 1, minor: 0 },
            GLLimits::default(),
        )
    }
}

impl Shaders {
    pub(crate) fn new(
        webgl_version: WebGLVersion,
        api_type: GlType,
        glsl_version: WebGLSLVersion,
        limits: GLLimits,
    ) -> Shaders {
        Shaders {
            webgl_version,
            api_type,
            glsl_version,
            limits,
            kinds: FxHashMap::default(),
            look_again_at: LEAST_KEPT,
        }
    }

    /// `exists` is whether GL has a shader of this name. A deleted shader that is attached to a
    /// program exists until the program lets it go, and can still be compiled. So the thread does
    /// not forget a shader when it is deleted, but now and then those that are gone.
    pub(crate) fn created(
        &mut self,
        shader: NativeShader,
        kind: u32,
        exists: impl Fn(NativeShader) -> bool,
    ) {
        if self.kinds.len() >= self.look_again_at {
            self.kinds.retain(|shader, _| exists(*shader));
            self.look_again_at = LEAST_KEPT.max(self.kinds.len() * 2);
        }
        self.kinds.insert(shader, kind);
    }

    /// What the driver gets for the page's `source`, or `None` if it is not valid in the
    /// languages of the context's version of WebGL.
    pub(crate) fn translate(
        &self,
        shader: NativeShader,
        source: &str,
        extensions: ShaderExtensions,
    ) -> Option<String> {
        let kind = *self.kinds.get(&shader)?;
        let target = ShaderTarget {
            webgl_version: self.webgl_version,
            api_type: self.api_type,
            glsl_version: self.glsl_version,
            limits: &self.limits,
        };
        target.translate(kind, source, extensions).source
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use super::*;

    type Context = (WebGLVersion, GlType, WebGLSLVersion);

    const VERTEX: u32 = glow::VERTEX_SHADER;
    const FRAGMENT: u32 = glow::FRAGMENT_SHADER;
    const GLSL_150: WebGLSLVersion = WebGLSLVersion {
        major: 1,
        minor: 50,
    };
    const GLSL_460: WebGLSLVersion = WebGLSLVersion {
        major: 4,
        minor: 60,
    };
    const NONE: ShaderExtensions = ShaderExtensions {
        standard_derivatives: false,
        shader_texture_lod: false,
        frag_depth: false,
    };

    /// Every kind of context, and how a translation of GLSL ES 1.00 and of 3.00 begins there.
    const CONTEXTS: [(Context, &str, &str); 5] = [
        ((WebGLVersion::WebGL1, GlType::Gl, GLSL_460), "", ""),
        ((WebGLVersion::WebGL1, GlType::Gles, GLSL_460), "", ""),
        (
            (WebGLVersion::WebGL2, GlType::Gl, GLSL_150),
            "#version 150\n",
            "#version 150\n",
        ),
        (
            (WebGLVersion::WebGL2, GlType::Gl, GLSL_460),
            "#version 330\n",
            "#version 330\n",
        ),
        (
            (WebGLVersion::WebGL2, GlType::Gles, GLSL_460),
            "",
            "#version 300 es\n",
        ),
    ];

    fn translate(
        (webgl_version, api_type, glsl_version): Context,
        kind: u32,
        source: &str,
        extensions: ShaderExtensions,
    ) -> Option<String> {
        let limits = GLLimits {
            max_vertex_attribs: 16,
            max_vertex_uniform_vectors: 256,
            max_fragment_uniform_vectors: 256,
            max_varying_vectors: 8,
            max_vertex_output_vectors: 16,
            max_fragment_input_vectors: 15,
            max_texture_image_units: 16,
            max_vertex_texture_image_units: 16,
            max_combined_texture_image_units: 32,
            max_draw_buffers: 4,
            ..Default::default()
        };
        let mut shaders = Shaders::new(webgl_version, api_type, glsl_version, limits);
        let shader = NativeShader(NonZeroU32::MIN);
        assert_eq!(
            shaders.translate(shader, source, extensions),
            None,
            "the thread made no such shader"
        );
        shaders.created(shader, kind, |_| true);
        shaders.translate(shader, source, extensions)
    }

    /// In the version for the context, never a newer one: that would have more than WebGL has.
    #[test]
    fn check_34_both_languages_are_translated_for_the_context() {
        let old = "attribute vec4 p; void main() { gl_Position = p; }";
        let new = "#version 300 es\nin vec4 p; void main() { gl_Position = p; }";
        for (context, old_begins, new_begins) in CONTEXTS {
            let translated = translate(context, VERTEX, old, NONE).expect("GLSL ES 1.00");
            assert!(translated.starts_with(old_begins), "{translated}");
            assert_eq!(translated.contains("#version"), !old_begins.is_empty());

            let translated = translate(context, VERTEX, new, NONE);
            assert_eq!(
                translated.is_some(),
                context.0 == WebGLVersion::WebGL2,
                "{context:?}"
            );
            if let Some(translated) = translated {
                assert!(translated.starts_with(new_begins), "{translated}");
            }
        }
    }

    /// Each of these is a language, or a word of one, that some driver takes.
    #[test]
    fn check_34_no_other_language_is_translated() {
        let body = "void main() { gl_Position = vec4(1.0); }\n";
        for (context, ..) in CONTEXTS {
            assert!(translate(context, VERTEX, body, NONE).is_some());
            for before in [
                "#version 110\n",
                "#version 120\n",
                "#version 130\n",
                "#version 150\n",
                "#version 310 es\n",
                "#version 320 es\n",
                "#version 330\n",
                "#version 330 compatibility\n",
                "#version 430\n",
                "#version 460\n",
                "#version 300 es\nnoperspective out float v;\n",
                "#version 300 es\nlayout(binding = 0, rgba8) uniform highp image2D i;\n",
                "#extension GL_ARB_compute_shader : require\n",
                "#extension GL_ARB_shader_storage_buffer_object : require\n",
                "noperspective varying float v;\n",
                "uniform sampler2DRect s;\n",
            ] {
                assert_eq!(
                    translate(context, VERTEX, &format!("{before}{body}"), NONE),
                    None,
                    "{context:?}: {before}"
                );
            }
        }
    }

    /// An index stays in its array, and a variable begins at zero, in both languages.
    #[test]
    fn check_34_a_translation_has_the_protections() {
        let vertex = "attribute float i; uniform vec4 values[7]; varying vec4 unwritten; \
             void main() { vec4 local; gl_Position = values[int(i)] + local; }";
        let vertex_300 = "#version 300 es\nin float i; uniform vec4 values[7]; \
             out vec4 unwritten; \
             void main() { vec4 local; gl_Position = values[int(i)] + local; }";
        let fragment_300 = "#version 300 es\nprecision highp float; out vec4 unwritten; \
             void main() {}";
        let assert_has = |context, kind, source, expected: &[&str]| {
            let mut translated = translate(context, kind, source, NONE)
                .unwrap_or_else(|| panic!("{context:?}: {source}"));
            // The layout does not matter.
            translated.retain(|c| !c.is_whitespace());
            for part in expected {
                assert!(
                    translated.contains(part),
                    "{context:?}: {part}: {translated}"
                );
            }
        };
        let in_a_vertex_shader = [
            "_uvalues[int(clamp(float(int(_ui)),",
            // The highest index of `values`.
            "6.0",
            "_ulocal=vec4(0.0,0.0,0.0,0.0)",
            "_uunwritten=vec4(0.0,0.0,0.0,0.0)",
        ];
        for (context, ..) in CONTEXTS {
            assert_has(context, VERTEX, vertex, &in_a_vertex_shader);
            assert_has(
                context,
                VERTEX,
                "void main() {}",
                &["gl_Position=vec4(0.0,0.0,0.0,0.0)"],
            );
            if context.0 == WebGLVersion::WebGL2 {
                assert_has(context, VERTEX, vertex_300, &in_a_vertex_shader);
                assert_has(
                    context,
                    FRAGMENT,
                    fragment_300,
                    &["_uunwritten=vec4(0.0,0.0,0.0,0.0)"],
                );
            }
        }
    }

    /// The words of an extension are there if the page has enabled it, and only then.
    #[test]
    fn check_34_an_extension_is_translated_if_it_is_enabled() {
        let derivatives = ShaderExtensions {
            standard_derivatives: true,
            ..NONE
        };
        let texture_lod = ShaderExtensions {
            shader_texture_lod: true,
            ..NONE
        };
        let frag_depth = ShaderExtensions {
            frag_depth: true,
            ..NONE
        };
        for (extensions, source) in [
            (
                derivatives,
                "#extension GL_OES_standard_derivatives : enable\nprecision mediump float; \
                 varying vec2 v; void main() { gl_FragColor = vec4(dFdx(v.x)); }",
            ),
            (
                texture_lod,
                "#extension GL_EXT_shader_texture_lod : enable\nprecision mediump float; \
                 varying vec2 v; uniform sampler2D s; \
                 void main() { gl_FragColor = texture2DLodEXT(s, v, 0.0); }",
            ),
            (
                frag_depth,
                "#extension GL_EXT_frag_depth : enable\n\
                 void main() { gl_FragDepthEXT = 0.5; gl_FragColor = vec4(1.0); }",
            ),
        ] {
            for api_type in [GlType::Gl, GlType::Gles] {
                let context = (WebGLVersion::WebGL1, api_type, GLSL_460);
                assert!(
                    translate(context, FRAGMENT, source, extensions).is_some(),
                    "{source}"
                );
                assert_eq!(translate(context, FRAGMENT, source, NONE), None, "{source}");
            }
        }
    }

    /// A page that makes and deletes shaders for ever does not fill the memory, and a shader that
    /// GL still has is not forgotten.
    #[test]
    fn shaders_that_are_gone_are_forgotten() {
        let mut shaders = Shaders::default();
        let first = NativeShader(NonZeroU32::MIN);
        for name in 1..10_000 {
            let shader = NativeShader(NonZeroU32::new(name).expect("counted from 1"));
            shaders.created(shader, VERTEX, |shader| shader == first);
            assert!(shaders.kinds.contains_key(&shader));
            assert!(shaders.kinds.contains_key(&first));
            assert!(shaders.kinds.len() <= LEAST_KEPT);
        }
    }

    /// A shader is translated as the kind that the driver has it as.
    #[test]
    fn check_34_a_source_is_of_the_kind_of_its_shader() {
        let context = (WebGLVersion::WebGL2, GlType::Gl, GLSL_460);
        let fragment = "precision mediump float; void main() { gl_FragColor = vec4(1.0); }";
        assert!(translate(context, FRAGMENT, fragment, NONE).is_some());
        assert_eq!(translate(context, VERTEX, fragment, NONE), None);
    }
}
