// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A stand-in for the page, for running a site's scripts in a bare engine. The same text runs
// on Boa and on SpiderMonkey. It is written in plain ECMAScript 2015 and uses only what both
// engines have.
//
// What it does: it gives the global object the names a page has (`window`, `document`,
// `navigator`, `location`, the constructors a script feature-tests for) as *stubs*. A stub is a
// function wrapped in a Proxy: reading any property of it gives another stub, calling it gives
// a stub, constructing it gives a stub, writing a property keeps the value. A script that
// touches the page therefore does not stop at the first missing name; it runs on, doing the
// work that is in the script itself. What the DOM would do is not done, and nothing a stub
// returns is a real node, so a script that depends on a real answer (a measured size, a found
// element, a network reply) takes the path for "nothing there".
//
// What it keeps real: timers and listeners for `load` and `DOMContentLoaded` are queued, and
// `__drain()` runs them once after all the scripts have run (five rounds at most, 500 calls at
// most). `localStorage` and `sessionStorage` work. Promise jobs are run by the host.
//
// `__site` is set by the host before this file runs.
(function () {
  "use strict";
  var g = globalThis;
  var queued = [];
  var listeners = [];
  var counts = { timers: 0, listeners: 0, errors: 0 };

  // Properties that lead away from the node: after three steps they end, so that a loop that
  // walks up to the root (`while (node = node.parentNode)`) ends.
  var WALKS = {
    parentNode: 1, parentElement: 1, nextSibling: 1, previousSibling: 1, firstChild: 1, lastChild: 1,
    nextElementSibling: 1, previousElementSibling: 1, firstElementChild: 1, lastElementChild: 1,
    offsetParent: 1, host: 1, ownerDocument: 1,
  };
  var EMPTY_STRINGS = {
    id: 1, className: 1, innerHTML: 1, outerHTML: 1, textContent: 1, innerText: 1, href: 1, src: 1, value: 1,
    title: 1, type: 1, rel: 1, name: 1, lang: 1, dir: 1, nodeValue: 1, cssText: 1, currentSrc: 1,
  };

  function stub(depth, own) {
    var target = function () {};
    var kept = new Map();
    var result = null;
    var handler = {
      get: function (t, key) {
        if (own !== undefined && Object.prototype.hasOwnProperty.call(own, key)) { return own[key]; }
        if (kept.has(key)) { return kept.get(key); }
        if (typeof key === "symbol") {
          if (key === Symbol.toPrimitive) { return function (hint) { return hint === "number" ? 0 : ""; }; }
          if (key === Symbol.iterator) {
            return function () { return { next: function () { return { done: true, value: undefined }; } }; };
          }
          return undefined;
        }
        if (key === "then" || key === "toJSON") { return undefined; }
        if (key === "prototype") { return t.prototype; }
        if (key === "length") { return 0; }
        if (key === "toString") { return function () { return ""; }; }
        if (key === "valueOf") { return function () { return 0; }; }
        if (key === "nodeType") { return 1; }
        if (key === "nodeName" || key === "tagName") { return "DIV"; }
        if (EMPTY_STRINGS[key] === 1) { return ""; }
        if (WALKS[key] === 1 && depth >= 3) { return null; }
        var child = stub(depth + 1);
        kept.set(key, child);
        return child;
      },
      set: function (t, key, value) {
        if (own !== undefined && Object.prototype.hasOwnProperty.call(own, key)) { own[key] = value; return true; }
        kept.set(key, value);
        return true;
      },
      has: function () { return true; },
      deleteProperty: function (t, key) { kept.delete(key); return true; },
      apply: function () { if (result === null) { result = stub(depth + 1); } return result; },
      construct: function () { return stub(depth + 1); },
    };
    return new Proxy(target, handler);
  }

  function define(name, value) {
    Object.defineProperty(g, name, { value: value, writable: true, configurable: true, enumerable: false });
  }

  function Storage() {
    var items = new Map();
    return {
      getItem: function (k) { k = String(k); return items.has(k) ? items.get(k) : null; },
      setItem: function (k, v) { items.set(String(k), String(v)); },
      removeItem: function (k) { items.delete(String(k)); },
      clear: function () { items.clear(); },
      key: function (i) { return Array.from(items.keys())[i] === undefined ? null : Array.from(items.keys())[i]; },
      get length() { return items.size; },
    };
  }

  function location() {
    var url = String(g.__site || "https://example.org/");
    var host = url.replace(/^[a-z]+:\/\//, "").replace(/\/.*$/, "");
    return stub(0, {
      href: url, origin: url.replace(/\/$/, ""), protocol: "https:", host: host, hostname: host,
      port: "", pathname: "/", search: "", hash: "", toString: function () { return url; },
    });
  }

  function listen(owner) {
    return function (type, callback) {
      if ((type === "DOMContentLoaded" || type === "load" || type === "readystatechange" || type === "pageshow") &&
          typeof callback === "function") {
        listeners.push({ owner: owner, type: String(type), callback: callback });
      }
    };
  }

  function timer(repeat) {
    return function (callback) {
      var args = Array.prototype.slice.call(arguments, 2);
      if (typeof callback === "function") {
        queued.push({ callback: callback, delay: Number(arguments[1]) || 0, args: args });
      }
      return ++counts.timers;
    };
  }

  var navigator = stub(0, {
    userAgent: "Mozilla/5.0 (X11; Linux x86_64; rv:153.0) Gecko/20100101 Firefox/153.0",
    platform: "Linux x86_64", language: "en-US", languages: ["en-US", "en"], cookieEnabled: true,
    hardwareConcurrency: 8, onLine: true, vendor: "", maxTouchPoints: 0, webdriver: false,
    doNotTrack: null,
  });
  var screen = stub(0, { width: 1920, height: 1080, availWidth: 1920, availHeight: 1080, colorDepth: 24, pixelDepth: 24 });
  var documentElement = stub(1);
  var body = stub(1);
  var head = stub(1);
  var cookie = "";
  var document = stub(0, {
    readyState: "complete", documentElement: documentElement, body: body, head: head, referrer: "",
    title: "", compatMode: "CSS1Compat", characterSet: "UTF-8", contentType: "text/html", hidden: false,
    visibilityState: "visible", nodeType: 9,
    get cookie() { return cookie; },
    set cookie(v) { cookie = String(v).split(";")[0]; },
    addEventListener: listen("document"),
    removeEventListener: function () {},
    getElementById: function () { return null; },
    querySelector: function () { return null; },
    querySelectorAll: function () { return []; },
    getElementsByTagName: function () { return [stub(2)]; },
    getElementsByClassName: function () { return []; },
    getElementsByName: function () { return []; },
  });
  document.location = location();

  var named = {
    window: g, self: g, top: g, parent: g, frames: g, globalThis: g,
    document: document, navigator: navigator, screen: screen, location: document.location,
    localStorage: Storage(), sessionStorage: Storage(),
    innerWidth: 1280, innerHeight: 800, outerWidth: 1280, outerHeight: 800, devicePixelRatio: 1,
    scrollX: 0, scrollY: 0, pageXOffset: 0, pageYOffset: 0, length: 0, name: "", closed: false,
    isSecureContext: true, origin: document.location.origin,
    setTimeout: timer(false), setInterval: timer(true), clearTimeout: function () {}, clearInterval: function () {},
    requestAnimationFrame: timer(false), cancelAnimationFrame: function () {},
    requestIdleCallback: timer(false), cancelIdleCallback: function () {},
    queueMicrotask: function (f) { Promise.resolve().then(f); },
    addEventListener: listen("window"), removeEventListener: function () {},
    dispatchEvent: function () { return true; },
    getComputedStyle: function () { return stub(1); },
    matchMedia: function () { return stub(1, { matches: false, media: "" }); },
    fetch: function () { return new Promise(function () {}); },
    atob: function (s) { return String(s); }, btoa: function (s) { return String(s); },
    performance: stub(0, {
      now: function () { return Date.now() - start; }, timeOrigin: start, mark: function () {},
      measure: function () {}, getEntries: function () { return []; },
      getEntriesByType: function () { return []; }, getEntriesByName: function () { return []; },
      timing: stub(1, {}), navigation: stub(1, { type: 0 }),
    }),
    console: stub(0, {
      log: function () {}, info: function () {}, warn: function () {}, error: function () {},
      debug: function () {}, trace: function () {}, group: function () {}, groupEnd: function () {},
      time: function () {}, timeEnd: function () {}, table: function () {}, assert: function () {},
    }),
  };
  var start = Date.now();
  Object.keys(named).forEach(function (name) { define(name, named[name]); });

  // Constructors and globals a script feature-tests for or uses on load. Each is a stub, unless the
  // engine already has a real one. `Intl`, `WebAssembly`, `SharedArrayBuffer` and `Atomics` are
  // left alone on purpose: an engine that lacks one of them should show it.
  ("XMLHttpRequest Image Audio Option Worker SharedWorker WebSocket EventSource Event CustomEvent " +
   "MutationObserver IntersectionObserver ResizeObserver PerformanceObserver URL URLSearchParams " +
   "AbortController AbortSignal FormData Blob File FileReader Headers Request Response TextEncoder " +
   "TextDecoder Node Element HTMLElement HTMLDocument HTMLInputElement HTMLFormElement HTMLAnchorElement " +
   "HTMLScriptElement HTMLImageElement HTMLIFrameElement SVGElement Document DocumentFragment " +
   "NodeList HTMLCollection Range Selection DOMParser XMLSerializer MessageChannel BroadcastChannel " +
   "Notification crypto indexedDB caches history speechSynthesis visualViewport customElements " +
   "CSS CSSStyleSheet ShadowRoot KeyboardEvent MouseEvent TouchEvent PointerEvent WheelEvent " +
   "DOMException DOMRect DOMTokenList FontFace Storage StorageEvent PopStateEvent HashChangeEvent " +
   "ServiceWorker ServiceWorkerRegistration MediaQueryList IDBKeyRange OffscreenCanvas " +
   "CanvasRenderingContext2D WebGLRenderingContext AudioContext webkitAudioContext RTCPeerConnection " +
   "MediaSource MediaRecorder " +
   "HTMLLinkElement HTMLMetaElement HTMLBodyElement HTMLHeadElement HTMLButtonElement HTMLSelectElement " +
   "HTMLTextAreaElement HTMLCanvasElement HTMLVideoElement HTMLAudioElement HTMLMediaElement HTMLStyleElement " +
   "HTMLTemplateElement HTMLDivElement HTMLSpanElement HTMLParagraphElement HTMLUListElement HTMLLIElement " +
   "HTMLTableElement HTMLLabelElement HTMLOptionElement HTMLSlotElement HTMLUnknownElement HTMLHtmlElement " +
   "HTMLTitleElement HTMLBaseElement HTMLPictureElement HTMLSourceElement HTMLDialogElement " +
   "SVGSVGElement SVGGraphicsElement SVGPathElement Text Comment CharacterData Attr NodeFilter TreeWalker " +
   "NodeIterator XMLHttpRequestUpload ProgressEvent ErrorEvent MessageEvent FocusEvent InputEvent " +
   "CompositionEvent DragEvent ClipboardEvent TransitionEvent AnimationEvent UIEvent EventTarget " +
   "DOMImplementation CSSStyleDeclaration CSSRule StyleSheet StyleSheetList Animation KeyframeEffect " +
   "DocumentTimeline Performance PerformanceEntry PerformanceNavigationTiming PerformanceResourceTiming " +
   "PerformanceMark PerformanceMeasure PerformancePaintTiming Navigator Screen Location History Window " +
   "MessagePort ImageData ImageBitmap Path2D TextMetrics Gamepad MediaStream MediaDevices " +
   "SpeechSynthesisUtterance Geolocation Permissions Clipboard ClipboardItem CredentialsContainer " +
   "PublicKeyCredential PaymentRequest WebGL2RenderingContext ReadableStream WritableStream TransformStream " +
   "CompressionStream DecompressionStream TextEncoderStream Lock LockManager ResizeObserverEntry " +
   "IntersectionObserverEntry MutationRecord ElementInternals trustedTypes TrustedTypePolicy " +
   "webkitURL webkitAudioContext WebKitMutationObserver MozMutationObserver " +
   "postMessage open close focus blur stop alert confirm prompt scroll scrollTo scrollBy getSelection " +
   "moveTo resizeTo resizeBy external chrome").split(" ").forEach(function (name) {
    if (!(name in g)) { define(name, stub(0)); }
  });
  "opener onload onerror onbeforeunload onunload onresize onscroll onmessage".split(" ").forEach(function (name) {
    if (!(name in g)) { define(name, null); }
  });
  "screenX screenY screenLeft screenTop".split(" ").forEach(function (name) { define(name, 0); });
  define("structuredClone", function (value) { return value; });
  // Some scripts treat these as real; give them the little they need.
  define("history", stub(0, { length: 1, state: null, pushState: function () {}, replaceState: function () {}, scrollRestoration: "auto" }));
  define("crypto", stub(0, { getRandomValues: function (a) { for (var i = 0; i < a.length; i++) { a[i] = (i * 2654435761) >>> 0; } return a; },
                              randomUUID: function () { return "00000000-0000-4000-8000-000000000000"; } }));

  function run(item) {
    try { item.callback.apply(g, item.args); } catch (e) { counts.errors++; }
  }

  // Runs what the page would run after its scripts: the listeners of `DOMContentLoaded` and `load`,
  // then the timers, a round at a time. Gives a line of counts.
  define("__drain", function () {
    var called = 0;
    var seen = listeners.splice(0);
    seen.forEach(function (l) { called++; try { l.callback.call(l.owner === "window" ? g : document, stub(1)); } catch (e) { counts.errors++; } });
    for (var round = 0; round < 5 && queued.length > 0 && called < 500; round++) {
      var batch = queued.splice(0).sort(function (a, b) { return a.delay - b.delay; });
      for (var i = 0; i < batch.length && called < 500; i++) { called++; run(batch[i]); }
    }
    return "callbacks=" + called + " listeners=" + seen.length + " timers_left=" + queued.length + " errors=" + counts.errors;
  });
})();
