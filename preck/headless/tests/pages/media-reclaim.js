// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Issue #797: a page may hold 8 players for video and 16 for audio elements. When they are
// taken, a paused or ended element that is out of view gives its player to the one that needs
// it, and the page is not told.
var VIDEOS = 8;
var out = document.getElementById("out");
var stage = document.getElementById("stage");
var step = "start";

function sleep(ms) {
  return new Promise(function (resolve) { setTimeout(resolve, ms); });
}

// Resolves at the next event of this name.
function next(target, name) {
  return new Promise(function (resolve) {
    target.addEventListener(name, resolve, { once: true });
  });
}

async function until(what, test) {
  for (var i = 0; i < 300; i++) {
    if (test()) return;
    await sleep(20);
  }
  throw new Error("never: " + what);
}

function expect(what, got, wanted) {
  if (got !== wanted) throw new Error(what + ": " + got + ", not " + wanted);
}

// The engine may let an element play before it knows how long the resource is. Until it does,
// a seek is ignored and the element keeps its player.
function lengthKnown(element) {
  return until("its length is known", function () { return isFinite(element.duration); });
}

// Each element in a block of its own that is higher than the view, so one is in view at a time.
function place(element) {
  var post = document.createElement("div");
  post.className = "post";
  post.appendChild(element);
  stage.appendChild(post);
  return element;
}

function video(source, attributes) {
  var element = document.createElement("video");
  element.muted = true;
  for (var name in attributes || {}) element.setAttribute(name, attributes[name]);
  if (source) element.src = source;
  return element;
}

// The colour of the picture that the element holds.
function picture(element) {
  var canvas = document.createElement("canvas");
  canvas.width = canvas.height = 4;
  var context = canvas.getContext("2d");
  context.drawImage(element, 0, 0, 4, 4);
  var p = context.getImageData(1, 1, 1, 1).data;
  if (p[3] === 0) return "nothing";
  if (p[0] > 180 && p[1] < 80 && p[2] < 80) return "red";
  return p[2] > 180 && p[0] < 80 && p[1] < 80 ? "blue" : "other";
}

var EVENTS = ["abort", "canplay", "canplaythrough", "durationchange", "emptied", "ended", "error",
  "loadeddata", "loadedmetadata", "loadstart", "pause", "play", "playing", "progress", "ratechange",
  "resize", "seeked", "seeking", "stalled", "suspend", "volumechange", "waiting"];

function record(element) {
  var seen = [];
  EVENTS.forEach(function (name) {
    element.addEventListener(name, function () { seen.push(name); });
  });
  return seen;
}

// Loops of a playing video, which no other element can take a player from.
async function fill(source, count) {
  var held = [];
  for (var i = 0; i < count; i++) {
    var element = video(source, { loop: "" });
    held.push(element);
    document.body.appendChild(element);
    // A player that is not in view and plays is still one that plays.
    element.style.position = "fixed";
    element.style.left = "-1000px";
    await element.play();
    // The caller may pause one and expect its player to be free.
    await lengthKnown(element);
  }
  return held;
}

function drop(elements) {
  elements.forEach(function (element) {
    element.removeAttribute("src");
    element.load();
    element.remove();
  });
}

function clear() {
  drop(Array.from(document.querySelectorAll("video, audio")));
  stage.textContent = "";
  scrollTo(0, 0);
}

// Runs the parts of a page one after another and writes what happened.
function run(name, parts, limit) {
  if (document.createElement("audio").canPlayType("audio/wav") === "") {
    // With `--sandbox` a content process decodes nothing (see media.html).
    out.textContent = name + ": all right, nothing is decoded here";
    return;
  }
  (async function () {
    var blob = await (await fetch("media-red.webm")).blob();
    var source = URL.createObjectURL(blob);
    for (var i = 0; i < parts.length; i++) await parts[i](source);
  })().then(
    function () { out.textContent = name + ": all right"; },
    function (error) { out.textContent = name + ": FAIL at " + step + ": " + error.message; }
  );
  // A page that is still not done says where it is instead of only running out of time.
  setTimeout(function () {
    if (out.textContent == "waiting") out.textContent = name + ": FAIL timed out at " + step;
  }, limit || 25000);
}
