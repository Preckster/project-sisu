/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `copyTexImage2D` and `copyTexSubImage2D` of a rectangle that is not wholly in the framebuffer
//! (#1142). A program of its own, because it chooses Mesa's renderer for the whole process.
mod common;

use std::rc::Rc;

use servo::{JSValue, WebViewBuilder};
use servo_config::prefs::Preferences;
use url::Url;

use crate::common::{ServoTest, WebViewDelegateImpl, evaluate_javascript};

/// Says "ok", or what is wrong. The framebuffer that is read is white all over.
const COPIES: &str = r#"
(() => {
  const problems = [];

  // Whether the texture that is bound, `size` texels wide and high, is white in the rectangle
  // and has `outside` in every channel elsewhere.
  function check(gl, what, size, [left, bottom, right, top], outside) {
    const texture = gl.getParameter(gl.TEXTURE_BINDING_2D);
    const framebuffer = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
    const texels = new Uint8Array(size * size * 4);
    gl.readPixels(0, 0, size, size, gl.RGBA, gl.UNSIGNED_BYTE, texels);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    let wrong = 0;
    for (let i = 0; i < texels.length; i++) {
      const x = (i >> 2) % size, y = Math.floor((i >> 2) / size);
      const inside = x >= left && x < right && y >= bottom && y < top;
      wrong += texels[i] !== (inside ? 255 : outside);
    }
    const error = gl.getError();
    if (wrong || error) problems.push(`${what}: ${wrong} bytes are wrong, error ${error}`);
  }

  // A texture of `size` by `size` texels, bound, with `value` in every byte.
  function filled(gl, size, value) {
    const texture = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, size, size, 0, gl.RGBA, gl.UNSIGNED_BYTE,
                  new Uint8Array(size * size * 4).fill(value));
    return texture;
  }

  for (const kind of ["webgl", "webgl2"]) {
    const canvas = document.createElement("canvas");
    canvas.width = canvas.height = 64;
    const gl = canvas.getContext(kind);
    if (!gl) {
      problems.push(`no ${kind}`);
      continue;
    }
    gl.clearColor(1, 1, 1, 1);
    gl.clear(gl.COLOR_BUFFER_BIT);

    // The memory that the next textures get has been used.
    const used = [];
    for (let i = 0; i < 16; i++) used.push(filled(gl, 256, 0xAB));
    gl.finish();
    used.forEach(texture => gl.deleteTexture(texture));

    const image = (x, y, size) => {
      gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
      gl.copyTexImage2D(gl.TEXTURE_2D, 0, gl.RGBA, x, y, size, size, 0);
    };
    image(-10, -20, 256);
    check(gl, `${kind}, over all edges`, 256, [10, 20, 74, 84], 0);
    image(40, 50, 256);
    check(gl, `${kind}, over the far edges`, 256, [0, 0, 24, 14], 0);
    for (const far of [-1000, 1000, -2147483648, 2147483647]) {
      image(far, 0, 256);
      check(gl, `${kind}, beside it at ${far}`, 256, [0, 0, 0, 0], 0);
    }
    image(8, 8, 32);
    check(gl, `${kind}, inside`, 32, [0, 0, 32, 32], 0);

    filled(gl, 256, 0x55);
    gl.copyTexSubImage2D(gl.TEXTURE_2D, 0, 5, 6, -10, -20, 100, 100);
    check(gl, `${kind}, a part over all edges`, 256, [15, 26, 79, 90], 0x55);
    filled(gl, 256, 0x55);
    gl.copyTexSubImage2D(gl.TEXTURE_2D, 0, 5, 6, 64, 0, 100, 100);
    check(gl, `${kind}, a part beside it`, 256, [0, 0, 0, 0], 0x55);

    // A framebuffer of the page's own is smaller than the canvas. WebGL 2 can read one and draw
    // to the other.
    const small = filled(gl, 16, 255);
    const target = kind === "webgl2" ? gl.READ_FRAMEBUFFER : gl.FRAMEBUFFER;
    gl.bindFramebuffer(target, gl.createFramebuffer());
    gl.framebufferTexture2D(target, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, small, 0);
    image(-4, -4, 256);
    check(gl, `${kind}, a framebuffer of the page`, 256, [4, 4, 20, 20], 0);
  }
  return problems.join("; ") || "ok";
})()
"#;

/// WebGL gives 0 for what a copy has no pixels for, and leaves the texels of an older texture as
/// they are. Mesa's `llvmpipe` clears the memory of each new texture, so that a page would see
/// zeros without our doing; `softpipe` does not.
#[test]
fn test_a_copy_from_outside_of_the_framebuffer() {
    // SAFETY: this is the only test of the program, and no other thread has been started yet that
    // reads the environment.
    unsafe { std::env::set_var("GALLIUM_DRIVER", "softpipe") };

    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut preferences = Preferences::default();
        preferences.network_proxy_mode = "none".into();
        preferences.dom_webgl2_enabled = true;
        builder.preferences(preferences)
    });
    let delegate = Rc::new(WebViewDelegateImpl::default());
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(Url::parse("data:text/html,<!DOCTYPE html>").unwrap())
        .delegate(delegate.clone())
        .build();
    assert_eq!(
        evaluate_javascript(&servo_test, webview.clone(), COPIES),
        Ok(JSValue::String("ok".into())),
    );
}
