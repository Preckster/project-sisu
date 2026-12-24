/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `copyTexImage2D`, `copyTexSubImage2D` and `readPixels` of what holds no pixels: a rectangle that
//! is not wholly in the framebuffer, and images that nothing was drawn to. And copies of an image
//! into itself (#1142). A program of its own, because it chooses Mesa's renderer for the whole
//! process.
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
  function check(gl, what, size, [left, bottom, right, top], outside, mayBeEmpty) {
    const texture = gl.getParameter(gl.TEXTURE_BINDING_2D);
    const framebuffer = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
    checkRead(gl, what, size, [left, bottom, right, top], outside, mayBeEmpty);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
  }

  // The same for the framebuffer that is bound. With `mayBeEmpty` 0 is right in the rectangle too.
  function checkRead(gl, what, size, [left, bottom, right, top], outside, mayBeEmpty = false) {
    const texels = new Uint8Array(size * size * 4).fill(0x77);
    gl.readPixels(0, 0, size, size, gl.RGBA, gl.UNSIGNED_BYTE, texels);
    let wrongInside = 0, wrongOutside = 0, notZero = 0;
    for (let i = 0; i < texels.length; i++) {
      const x = (i >> 2) % size, y = Math.floor((i >> 2) / size);
      const inside = x >= left && x < right && y >= bottom && y < top;
      if (texels[i] === (inside ? 255 : outside)) continue;
      if (inside && mayBeEmpty && texels[i] === 0) continue;
      if (inside) wrongInside++; else wrongOutside++;
      notZero += texels[i] !== 0;
    }
    const error = gl.getError();
    if (wrongInside || wrongOutside || error) {
      problems.push(`${what}: ${wrongInside} bytes are wrong inside and ${wrongOutside} outside, ` +
                    `${notZero} of them not 0, error ${error}`);
    }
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

    // The memory that the next textures and renderbuffers get has been used.
    const dirty = () => {
      const used = [];
      for (let i = 0; i < 16; i++) used.push(filled(gl, 256, 0xAB));
      gl.finish();
      used.forEach(texture => gl.deleteTexture(texture));
    };
    dirty();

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

    const nothing = [0, 0, 0, 0], corner = [0, 0, 16, 16], all = [0, 0, 256, 256];
    const attach = (where, texture, side = gl.TEXTURE_2D) =>
      gl.framebufferTexture2D(where, gl.COLOR_ATTACHMENT0, side, texture, 0);
    const framebuffer = (where, texture, side) => {
      const made = gl.createFramebuffer();
      gl.bindFramebuffer(where, made);
      if (texture) attach(where, texture, side);
      return made;
    };

    // Each side of a cube map has a size of its own. On Windows the texels of a cube map whose
    // sides differ do not arrive in the copy, so inside they may be 0 there. Outside they have to
    // be 0 everywhere.
    const cubeMap = sizeOf => {
      const made = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_CUBE_MAP, made);
      for (let side = 0; side < 6; side++) {
        const size = sizeOf(side);
        gl.texImage2D(gl.TEXTURE_CUBE_MAP_POSITIVE_X + side, 0, gl.RGBA, size, size, 0, gl.RGBA,
                      gl.UNSIGNED_BYTE, new Uint8Array(size * size * 4).fill(255));
      }
      return made;
    };
    const cube = cubeMap(side => side ? 16 : 256), evenCube = cubeMap(() => 16);
    for (const [name, source, mayBeEmpty] of [
      ["a cube map with sides of two sizes", cube, onWindows],
      ["a cube map with sides of one size", evenCube, false],
    ]) {
      for (const side of ["NEGATIVE_X", "POSITIVE_Y"]) {
        framebuffer(target, source, gl[`TEXTURE_CUBE_MAP_${side}`]);
        dirty();
        image(0, 0, 256);
        check(gl, `${kind}, the side ${side} of ${name}`, 256, corner, 0, mayBeEmpty);
      }
    }

    // A cube map is no 2D texture, so the framebuffer keeps the one that it has.
    framebuffer(target, small);
    attach(target, cube);
    if (gl.getError() !== gl.INVALID_OPERATION) problems.push(`${kind}: a cube map as 2D`);
    dirty();
    image(0, 0, 256);
    check(gl, `${kind}, after a cube map was refused`, 256, corner, 0);

    // The texture of two framebuffers gets smaller.
    const shared = filled(gl, 256, 255);
    const first = framebuffer(target, shared);
    framebuffer(target, shared);
    if (kind === "webgl2") gl.bindFramebuffer(target, first);
    gl.bindTexture(gl.TEXTURE_2D, shared);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 16, 16, 0, gl.RGBA, gl.UNSIGNED_BYTE,
                  new Uint8Array(16 * 16 * 4).fill(255));
    if (kind === "webgl") gl.bindFramebuffer(target, first);
    dirty();
    image(0, 0, 256);
    check(gl, `${kind}, a texture that got smaller`, 256, corner, 0);

    // A renderbuffer with new storage is empty, whatever was drawn to the old one, and whichever
    // of its framebuffers is bound then.
    const format = kind === "webgl2" ? gl.RGBA8 : gl.RGBA4;
    const renderbuffer = size => {
      const made = gl.createRenderbuffer();
      gl.bindRenderbuffer(gl.RENDERBUFFER, made);
      gl.renderbufferStorage(gl.RENDERBUFFER, format, size, size);
      return made;
    };
    const attachBuffer = (where, buffer) =>
      gl.framebufferRenderbuffer(where, gl.COLOR_ATTACHMENT0, gl.RENDERBUFFER, buffer);
    for (const bound of ["the canvas", "another"]) {
      for (const how of ["read", "copied"]) {
        const buffer = renderbuffer(128);
        const [drawn, other] = [0, 1].map(() => {
          const made = framebuffer(gl.FRAMEBUFFER);
          attachBuffer(gl.FRAMEBUFFER, buffer);
          gl.clear(gl.COLOR_BUFFER_BIT);
          return made;
        });
        gl.bindFramebuffer(gl.FRAMEBUFFER, bound === "another" ? other : null);
        dirty();
        gl.renderbufferStorage(gl.RENDERBUFFER, format, 256, 256);
        gl.bindFramebuffer(gl.FRAMEBUFFER, drawn);
        const what = `${kind}, a renderbuffer with new storage, ${bound} bound, ${how}`;
        if (how === "read") {
          checkRead(gl, what, 256, nothing, 0);
        } else {
          image(0, 0, 256);
          check(gl, what, 256, nothing, 0);
        }
      }
    }

    // An image is not copied into itself, and stays as it is. The other levels and sides of its
    // texture are other images.
    const gives = (what, expected, copy) => {
      copy();
      const error = gl.getError();
      if (error !== expected) problems.push(`${kind}, ${what}: error ${error}`);
    };
    const into = (side, level, x, y, size, format = gl.RGBA) =>
      gl.copyTexImage2D(side, level, format, x, y, size, size, 0);
    const partInto = side => gl.copyTexSubImage2D(side, 0, 0, 0, 8, 8, 16, 16);
    for (const where of new Set([target, gl.FRAMEBUFFER])) {
      const own = filled(gl, 256, 0x55);
      framebuffer(where, own);
      for (const [how, copy] of [
        ["of the same size", () => into(gl.TEXTURE_2D, 0, 0, 0, 256)],
        ["of a smaller size", () => into(gl.TEXTURE_2D, 0, 0, 0, 128)],
        ["over the edges", () => into(gl.TEXTURE_2D, 0, -8, -8, 256)],
        ["in another format", () => into(gl.TEXTURE_2D, 0, 0, 0, 256, gl.RGB)],
        ["in part", () => partInto(gl.TEXTURE_2D)],
      ]) {
        const what = `an image into itself, ${how}, bound to ${where}`;
        gives(what, gl.INVALID_OPERATION, copy);
        checkRead(gl, `${kind}, ${what}`, 256, nothing, 0x55);
      }
      gives("another level", gl.NO_ERROR, () => into(gl.TEXTURE_2D, 1, 0, 0, 128));
      checkRead(gl, `${kind}, after a copy into another level`, 256, nothing, 0x55);
    }
    framebuffer(target, evenCube, gl.TEXTURE_CUBE_MAP_POSITIVE_X);
    gl.bindTexture(gl.TEXTURE_CUBE_MAP, evenCube);
    for (const [name, expected] of [
      ["POSITIVE_X", gl.INVALID_OPERATION],
      ["NEGATIVE_X", gl.NO_ERROR],
    ]) {
      const side = gl[`TEXTURE_CUBE_MAP_${name}`];
      gives(`+X into a part of ${name}`, expected, () =>
        gl.copyTexSubImage2D(side, 0, 0, 0, 8, 8, 8, 8));
      gives(`+X into ${name}`, expected, () => into(side, 0, 0, 0, 16));
    }
    checkRead(gl, `${kind}, a side after copies from it`, 16, corner, 0);

    // A framebuffer that was not bound keeps a texture that is deleted. A new texture is another
    // image, also when GL gives it the name of the deleted one.
    const gone = filled(gl, 256, 255);
    const holder = framebuffer(target, gone);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.deleteTexture(gone);
    gl.bindFramebuffer(target, holder);
    gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
    gives("a deleted texture into a new one", gl.NO_ERROR, () => into(gl.TEXTURE_2D, 0, 0, 0, 256));
    check(gl, `${kind}, a copy of a deleted texture`, 256, all, 0);

    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    if (kind === "webgl") continue;

    // The image that is read is the one that the page chose with `readBuffer`.
    const unread = filled(gl, 256, 255), chosen = filled(gl, 256, 255);
    framebuffer(gl.READ_FRAMEBUFFER, unread);
    gl.framebufferTexture2D(
      gl.READ_FRAMEBUFFER, gl.COLOR_ATTACHMENT1, gl.TEXTURE_2D, chosen, 0);
    gl.readBuffer(gl.COLOR_ATTACHMENT1);
    gives("the chosen image", gl.INVALID_OPERATION, () => partInto(gl.TEXTURE_2D));
    gl.bindTexture(gl.TEXTURE_2D, unread);
    gives("the image that is not chosen", gl.NO_ERROR, () => partInto(gl.TEXTURE_2D));
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);

    // What is read is the framebuffer for reading, not the one for drawing.
    for (const how of ["read", "copied", "copied in part"]) {
      dirty();
      const buffer = renderbuffer(256);
      framebuffer(gl.READ_FRAMEBUFFER);
      attachBuffer(gl.READ_FRAMEBUFFER, buffer);
      const what = `a renderbuffer that nothing was drawn to, ${how}`;
      if (how === "read") {
        checkRead(gl, what, 256, nothing, 0);
        gl.bindFramebuffer(gl.FRAMEBUFFER, null);
        continue;
      }
      if (how === "copied") {
        image(0, 0, 256);
      } else {
        filled(gl, 256, 0x55);
        gl.copyTexSubImage2D(gl.TEXTURE_2D, 0, 0, 0, 0, 0, 256, 256);
      }
      check(gl, what, 256, nothing, 0);
    }

    // Alpha cannot come from an image without it, whatever is bound for drawing.
    const opaque = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, opaque);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, 16, 16, 0, gl.RGB, gl.UNSIGNED_BYTE, null);
    framebuffer(gl.READ_FRAMEBUFFER, opaque);
    image(0, 0, 16);
    if (gl.getError() !== gl.INVALID_OPERATION) problems.push("alpha from an image without it");
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);

    // A framebuffer whose images differ in size is not complete, so clearing it does nothing, and
    // the renderbuffer is still one that nothing was drawn to.
    dirty();
    const buffer = renderbuffer(256);
    const other = filled(gl, 256, 255);
    const mixed = framebuffer(gl.FRAMEBUFFER);
    attachBuffer(gl.FRAMEBUFFER, buffer);
    const attachOther = texture => gl.framebufferTexture2D(
      gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT1, gl.TEXTURE_2D, texture, 0);
    attachOther(other);
    framebuffer(gl.FRAMEBUFFER, other);
    gl.bindFramebuffer(gl.FRAMEBUFFER, mixed);
    gl.bindTexture(gl.TEXTURE_2D, other);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA8, 16, 16);
    gl.clear(gl.COLOR_BUFFER_BIT);
    if (gl.getError() !== gl.INVALID_FRAMEBUFFER_OPERATION) problems.push("images of two sizes");
    attachOther(null);
    checkRead(gl, "after images of two sizes", 256, nothing, 0);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);

    // An image goes to the framebuffer at the target that the page names.
    const large = filled(gl, 256, 255);
    framebuffer(gl.FRAMEBUFFER, small);
    framebuffer(gl.DRAW_FRAMEBUFFER, small);
    attach(gl.READ_FRAMEBUFFER, large);
    dirty();
    image(0, 0, 256);
    check(gl, "an image for the framebuffer that is read", 256, all, 0);

    // A deleted framebuffer is bound nowhere, so the canvas is read.
    const deleted = framebuffer(gl.FRAMEBUFFER, large);
    gl.deleteFramebuffer(deleted);
    dirty();
    image(0, 0, 256);
    check(gl, "after a framebuffer was deleted", 256, [0, 0, 64, 64], 0);

    // Both framebuffers stay bound when the canvas gets a size.
    framebuffer(gl.READ_FRAMEBUFFER, large);
    framebuffer(gl.DRAW_FRAMEBUFFER, small);
    canvas.width = 64;
    dirty();
    image(0, 0, 256);
    check(gl, "after the canvas got a size", 256, all, 0);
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
    let script = format!("const onWindows = {};\n{COPIES}", cfg!(windows));
    assert_eq!(
        evaluate_javascript(&servo_test, webview.clone(), script),
        Ok(JSValue::String("ok".into())),
    );
}
