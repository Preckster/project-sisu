// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Which shader sources reach the graphics driver (#1158,
//! `docs/design/process-broker/1158-shader-languages.md`).
//!
//! WebGL has the shader languages GLSL ES 1.00 and 3.00. The script translates them with ANGLE
//! into what the driver takes, and sends the translation. The sender is a content process, so the
//! translation is held here to the versions, extensions and directives that stand for those two
//! languages. Only the lines with a `#` are looked at, not the rest of the source.

use servo_canvas_traits::webgl::WebGLVersion;

/// The extensions that the translation names, for what WebGL and its extensions have.
const EXTENSIONS: [&str; 9] = [
    // Desktop GL.
    "GL_ARB_explicit_attrib_location",
    "GL_ARB_gpu_shader5",
    "GL_ARB_shader_bit_encoding",
    "GL_ARB_shader_texture_lod",
    "GL_ARB_shading_language_packing",
    "GL_EXT_gpu_shader5",
    // OpenGL ES; the names of WebGL 1's own extensions.
    "GL_EXT_frag_depth",
    "GL_EXT_shader_texture_lod",
    "GL_OES_standard_derivatives",
];

/// The other lines with a `#` that the translation has.
const DIRECTIVES: [&str; 9] = [
    "#pragma STDGL invariant(all)",
    "#define emu_precision",
    "#define emu_precision highp",
    "#define emu_precision mediump",
    "#if defined(GL_FRAGMENT_PRECISION_HIGH)",
    "#if defined(GL_ARB_shading_language_packing)",
    "#if !defined(GL_ARB_shading_language_packing)",
    "#else",
    "#endif",
];

/// Whether `source` is in a version that the translation for `webgl_version` has, and names no
/// extension beyond [`EXTENSIONS`]. `is_embedded` is whether the context is one of OpenGL ES.
///
/// Every `#` has to be on a line that is known word for word. So it does not matter how a driver
/// reads comments, line ends or continued lines. The other lines are not looked at.
pub(crate) fn is_webgl_source(
    source: &str,
    webgl_version: WebGLVersion,
    is_embedded: bool,
) -> bool {
    let (version, rest) = match source.split_once('\n') {
        Some((first, rest)) if first.starts_with("#version") => (Some(first), rest),
        _ => (None, source),
    };
    // Without a line for it, the version is 1.10 on desktop GL and 1.00 on OpenGL ES.
    let is_known = match (webgl_version, is_embedded) {
        (WebGLVersion::WebGL1, false) => matches!(version, None | Some("#version 120")),
        (WebGLVersion::WebGL1, true) => version.is_none(),
        (WebGLVersion::WebGL2, false) => {
            matches!(version, Some("#version 150" | "#version 330"))
        },
        (WebGLVersion::WebGL2, true) => matches!(version, None | Some("#version 300 es")),
    };
    is_known &&
        rest.split('\n')
            .all(|line| !line.contains('#') || is_known_directive(line.trim_start_matches(' ')))
}

fn is_known_directive(line: &str) -> bool {
    let Some(extension) = line.strip_prefix("#extension ") else {
        return DIRECTIVES.contains(&line);
    };
    extension.split_once(" : ").is_some_and(|(name, behavior)| {
        EXTENSIONS.contains(&name) && matches!(behavior, "require" | "enable" | "warn" | "disable")
    })
}

#[cfg(test)]
mod tests {
    use mozangle::shaders::{
        BuiltInResources, CompileOptions, Output, ShaderValidator, initialize,
    };

    use super::*;

    const VERTEX: u32 = glow::VERTEX_SHADER;
    const FRAGMENT: u32 = glow::FRAGMENT_SHADER;

    /// The translation of shaders that make ANGLE write each of its directives is taken, for
    /// every kind of driver.
    #[test]
    fn check_34_what_the_translator_writes_is_taken() {
        initialize().expect("ANGLE");
        let resources = BuiltInResources {
            OES_standard_derivatives: 1,
            EXT_shader_texture_lod: 1,
            EXT_frag_depth: 1,
            FragmentPrecisionHigh: 1,
            ..Default::default()
        };
        let extensions = "#extension GL_OES_standard_derivatives : enable\n\
             #extension GL_EXT_shader_texture_lod : warn\n\
             #extension GL_EXT_frag_depth : require\n\
             precision mediump float; varying vec2 v; uniform sampler2D s;\n\
             void main() { gl_FragDepthEXT = dFdx(v.x); \
             gl_FragColor = texture2DLodEXT(s, v, 0.0) + vec4(atan(v.x, v.y)); }";
        let invariant = "#pragma STDGL invariant(all)\n\
             attribute vec4 p; varying vec2 v; void main() { v = p.xy; gl_Position = p; }";
        let all = "#extension all : disable\nvoid main() { gl_FragColor = vec4(1.0); }";
        let old = [(FRAGMENT, extensions), (VERTEX, invariant), (FRAGMENT, all)];
        let packing = "#version 300 es\nprecision highp float; uniform highp uint u;\n\
             layout(location = 0) out vec4 c; void main() { \
             uint p = packHalf2x16(vec2(u)) + packSnorm2x16(vec2(u)) + packUnorm2x16(vec2(u)); \
             c = vec4(unpackHalf2x16(p), unpackSnorm2x16(p)) + vec4(unpackUnorm2x16(p), \
             uintBitsToFloat(p), atan(float(p), 2.0)); }";
        let plain = "#version 300 es\nlayout(location = 1) in vec4 p; \
             void main() { gl_Position = p; }";
        let new = [(FRAGMENT, packing), (VERTEX, plain)];

        let check = |webgl_version, is_embedded, (kind, source): (u32, &str), begins: &str| {
            let output = match (webgl_version, is_embedded, begins) {
                (_, true, _) => Output::Essl,
                (WebGLVersion::WebGL1, ..) => Output::Glsl,
                (_, _, "#version 150\n") => Output::Glsl150Core,
                _ => Output::Glsl330Core,
            };
            let validator = match webgl_version {
                WebGLVersion::WebGL1 => ShaderValidator::for_webgl(kind, output, &resources),
                WebGLVersion::WebGL2 => ShaderValidator::for_webgl2(kind, output, &resources),
            }
            .expect("a translator");
            validator
                .compile(&[source], CompileOptions::mozangle())
                .unwrap_or_else(|_| panic!("{source}: {}", validator.info_log()));
            let translated = validator.object_code();
            assert!(translated.starts_with(begins), "{translated}");
            assert!(
                is_webgl_source(&translated, webgl_version, is_embedded),
                "{webgl_version:?}, embedded: {is_embedded}: {translated}"
            );
        };
        for source in old {
            check(WebGLVersion::WebGL1, false, source, "");
            check(WebGLVersion::WebGL1, true, source, "");
            // WebGL 2 has the older language too.
            if source.1 != extensions {
                check(WebGLVersion::WebGL2, false, source, "#version 150\n");
                check(WebGLVersion::WebGL2, false, source, "#version 330\n");
                check(WebGLVersion::WebGL2, true, source, "");
            }
        }
        for source in new {
            check(WebGLVersion::WebGL2, false, source, "#version 150\n");
            check(WebGLVersion::WebGL2, false, source, "#version 330\n");
            check(WebGLVersion::WebGL2, true, source, "#version 300 es\n");
        }
    }

    #[test]
    fn check_34_no_other_version_is_taken() {
        use WebGLVersion::{WebGL1, WebGL2};
        for (webgl_version, is_embedded, taken) in [
            (WebGL1, false, &["", "#version 120\n"][..]),
            (WebGL1, true, &[""]),
            (WebGL2, false, &["#version 150\n", "#version 330\n"]),
            (WebGL2, true, &["", "#version 300 es\n"]),
        ] {
            for version in [
                "",
                "#version 100\n",
                "#version 110\n",
                "#version 120\n",
                "#version 130\n",
                "#version 140\n",
                "#version 150\n",
                "#version 150 compatibility\n",
                "#version 300 es\n",
                "#version 310 es\n",
                "#version 320 es\n",
                "#version 330\n",
                "#version 330 compatibility\n",
                "#version 400\n",
                "#version 430\n",
                "#version 460\n",
            ] {
                let source = format!("{version}void main() {{}}\n");
                assert_eq!(
                    is_webgl_source(&source, webgl_version, is_embedded),
                    taken.contains(&version),
                    "{webgl_version:?}, embedded: {is_embedded}: {version}"
                );
            }
        }
    }

    /// Whatever a driver makes of it: a version or an extension that is not on a line of its own.
    #[test]
    fn check_34_no_other_directive_is_taken() {
        let is_taken = |line: &str| {
            is_webgl_source(
                &format!("#version 330\n{line}\n"),
                WebGLVersion::WebGL2,
                false,
            )
        };
        assert!(is_taken("#extension GL_ARB_gpu_shader5 : enable"));
        assert!(is_taken("    #else"));
        for line in [
            "#version 330",
            "#version 430",
            "/**/ #version 430",
            "#extension GL_ARB_compute_shader : enable",
            "#extension GL_ARB_gpu_shader5 : enable\r#version 430",
            "#extension GL_ARB_gpu_shader5 : enable, GL_ARB_compute_shader : enable",
            "#extension all : enable",
            "#extension  GL_ARB_gpu_shader5 : enable",
            "# extension GL_ARB_compute_shader : enable",
            "#\\\nextension GL_ARB_compute_shader : enable",
            "#define A",
            "#else \\",
            "void main() {} #endif",
        ] {
            assert!(!is_taken(line), "{line}");
        }
        for source in [
            "\n#version 330\n",
            " #version 330\n",
            "/*\n#version 330\n*/",
            "#version 330",
            "#version 330\r\n",
        ] {
            assert!(
                !is_webgl_source(source, WebGLVersion::WebGL2, false),
                "{source}"
            );
        }
    }
}
