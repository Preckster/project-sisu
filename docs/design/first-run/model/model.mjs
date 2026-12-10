// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A throwaway model of the rules in ../../first-run.md. It exists to work the
// examples of that document mechanically, and for nothing else: it is not
// part of the browser, and it goes when the unit tests of section 13.1 exist.
//
// Each part is marked with the rules of the document that it carries out.
// The model knows nothing about drawing: a "view" is a list of controls in
// the order in which they stand on the screen.

// ---------- FX: every word of the screen ----------

const PLACEHOLDER = "To be written by a lawyer and the owner.";

export const STRINGS = {
  window_title: "Before you start",
  step: "Step {n} of {total}",
  s1_heading: "Before you start",
  s1_privacy_heading: "Privacy notice",
  s1_privacy_short: `[PLACEHOLDER: the short privacy notice, in a few plain sentences. ${PLACEHOLDER}]`,
  s1_read_privacy: "Read the full privacy notice",
  s1_terms_heading: "Terms of use",
  s1_terms_short: `[PLACEHOLDER: one or two sentences that say what the terms of use are. ${PLACEHOLDER}]`,
  s1_read_terms: "Read the full terms of use",
  s1_accept_meaning: `[PLACEHOLDER: the sentence that says what choosing "Accept and continue" means. ${PLACEHOLDER}]`,
  quit_note: "If you quit, nothing is saved on this computer and nothing is sent.",
  quit: "Quit",
  accept: "Accept and continue",
  back: "Back",
  full_privacy_heading: "Privacy notice",
  full_privacy_text: `[PLACEHOLDER: the full privacy notice. ${PLACEHOLDER}]`,
  full_terms_heading: "Terms of use",
  full_terms_text: `[PLACEHOLDER: the full terms of use. ${PLACEHOLDER}]`,
  full_version: "Version: {id}",
  full_address: "This text is also at {address}",
  copy_address: "Copy address",
  address_copied: "Address copied.",
  s2_heading: "Choose a protection mode",
  s2_intro:
    "Both modes block ads and trackers, and neither sends anything about you to the makers of this browser. You can change the mode later in Settings, under Privacy and protection.",
  mode_group: "Protection mode",
  mode_uf: "User-friendly",
  uf_1: "You stay signed in to sites when you close the browser.",
  uf_2: "A site shown inside another site, such as an embedded video, cannot use its cookies to follow you from one site to the next.",
  uf_3: 'A page without encryption opens, marked "Not secure".',
  mode_pf: "Privacy first",
  pf_1: "Every time you close the browser, cookies and site data are deleted, so you are signed out of every site.",
  pf_2: "A site shown inside another site cannot store cookies at all.",
  pf_3: "A page without encryption opens only after you agree.",
  pf_warning: "Some sites will not work properly, and some logins will not be kept.",
  compare: "Compare the two modes",
  start: "Start browsing",
  no_choice: "Choose User-friendly or Privacy first to continue.",
  cmp_heading: "What each mode sets",
  cmp_col_what: "Setting",
  cmp_embedded: "Cookies of a site shown inside another site",
  cmp_embedded_uf: "Kept apart for each site it is shown in",
  cmp_embedded_pf: "Not stored and not sent",
  cmp_close: "Cookies and site data when you close the browser",
  cmp_close_uf: "Kept",
  cmp_close_pf: "Deleted, except for sites you choose to keep",
  cmp_http: "Pages without encryption",
  cmp_http_uf: 'Opened, marked "Not secure"',
  cmp_http_pf: "Tried with encryption first; opened without it only after you agree",
  cmp_blocking: "Blocking ads and trackers",
  cmp_blocking_both: "On",
  cmp_makers: "Sent to the makers of this browser",
  cmp_makers_both: "Nothing",
};

// Where each string is used, for the table of section 12.
export const STRING_USE = {
  window_title: "The title of the window, followed by the application's name, which comes from the one constant that holds it",
  step: "Top right of both steps; when the installer has answered one step, the line is left out",
  s1_heading: "Step 1, heading",
  s1_privacy_heading: "Step 1, heading of the first part",
  s1_privacy_short: "Step 1, the short notice",
  s1_read_privacy: "Step 1, button",
  s1_terms_heading: "Step 1, heading of the second part",
  s1_terms_short: "Step 1, under that heading",
  s1_read_terms: "Step 1, button",
  s1_accept_meaning: "Step 1, above the buttons",
  quit_note: "Both steps, above the buttons",
  quit: "Both steps, button",
  accept: "Step 1, button",
  back: "Step 2, and every view opened from a step, button",
  full_privacy_heading: "The full privacy notice, heading",
  full_privacy_text: "The full privacy notice, the text",
  full_terms_heading: "The full terms, heading",
  full_terms_text: "The full terms, the text",
  full_version: "Both full texts, under the heading",
  full_address: "Both full texts, under the text",
  copy_address: "Both full texts, button",
  address_copied: "Both full texts, said after the button is pressed",
  s2_heading: "Step 2, heading",
  s2_intro: "Step 2, under the heading",
  mode_group: "Step 2, the name of the group of two choices",
  mode_uf: "Step 2, first choice",
  uf_1: "Step 2, first choice, sentence 1",
  uf_2: "Step 2, first choice, sentence 2",
  uf_3: "Step 2, first choice, sentence 3",
  mode_pf: "Step 2, second choice",
  pf_1: "Step 2, second choice, sentence 1",
  pf_2: "Step 2, second choice, sentence 2",
  pf_3: "Step 2, second choice, sentence 3",
  pf_warning: "Step 2, second choice, on a line of its own",
  compare: "Step 2, button",
  start: "Step 2, button",
  no_choice: "Step 2, shown and said when \"Start browsing\" is pressed with nothing chosen",
  cmp_heading: "The comparison, heading",
  cmp_col_what: "The comparison, first column; the other two columns are headed by the names of the modes",
  cmp_embedded: "The comparison, row 1",
  cmp_embedded_uf: "The comparison, row 1",
  cmp_embedded_pf: "The comparison, row 1",
  cmp_close: "The comparison, row 2",
  cmp_close_uf: "The comparison, row 2",
  cmp_close_pf: "The comparison, row 2",
  cmp_http: "The comparison, row 3",
  cmp_http_uf: "The comparison, row 3",
  cmp_http_pf: "The comparison, row 3",
  cmp_blocking: "The comparison, row 4",
  cmp_blocking_both: "The comparison, row 4, both modes",
  cmp_makers: "The comparison, row 5",
  cmp_makers_both: "The comparison, row 5, both modes",
};

// FN9: the strings that are legal wording, and so are placeholders.
export const LEGAL = ["s1_privacy_short", "s1_terms_short", "s1_accept_meaning", "full_privacy_text", "full_terms_text"];

// ---------- FP: what each mode sets ----------

export const MODES = ["user-friendly", "privacy-first"];
export const MODE_NAME = { "user-friendly": STRINGS.mode_uf, "privacy-first": STRINGS.mode_pf };

// FP1: the settings a mode governs. `sentence` names the sentence of each
// description that states the value (FM5); `built` says whether the engine
// can carry out both values today (section 14).
export const SETTINGS = [
  {
    key: "cookies.third_party",
    what: "Cookies and storage of a site shown inside another site",
    values: { "user-friendly": "partitioned", "privacy-first": "blocked" },
    means: {
      "user-friendly": "kept apart for each site it is shown in",
      "privacy-first": "not stored, and not sent",
    },
    leaves: {
      "user-friendly":
        "Nothing to the makers. An embedded site gets back only the cookies it set while shown inside this same site",
      "privacy-first": "Nothing. An embedded site gets no cookies",
    },
    sentence: { "user-friendly": "uf_2", "privacy-first": "pf_2" },
    built: false,
  },
  {
    key: "site_data.clear_on_close",
    what: "Cookies and site data when the browser closes",
    values: { "user-friendly": "off", "privacy-first": "on" },
    means: {
      "user-friendly": "kept until they run out or the person clears them",
      "privacy-first": "deleted for every site that is not on the list of sites to keep",
    },
    leaves: {
      "user-friendly":
        "Nothing to the makers. On a later visit a site gets its own cookies back, which is how it keeps a person signed in",
      "privacy-first": "Nothing. After the browser was closed, a site gets no cookie from before",
    },
    sentence: { "user-friendly": "uf_1", "privacy-first": "pf_1" },
    built: false,
  },
  {
    key: "connections.https_only",
    what: "An address that begins with `http:`",
    values: { "user-friendly": "off", "privacy-first": "on" },
    means: {
      "user-friendly": 'loaded as it is written, and marked "Not secure"',
      "privacy-first": "tried with encryption first; if that fails, the browser asks before it opens the page without",
    },
    leaves: {
      "user-friendly":
        "Nothing to the makers. What goes to and from such a page can be read on the network on the way",
      "privacy-first":
        "Nothing. The try with encryption goes to the same host that was asked for; nothing goes out without encryption until the person agrees",
    },
    sentence: { "user-friendly": "uf_3", "privacy-first": "pf_3" },
    built: false,
  },
  {
    key: "fingerprinting.protection",
    what: "Protection against fingerprinting",
    values: { "user-friendly": "standard", "privacy-first": "strict" },
    means: {
      "user-friendly": "the protections that are not known to break sites; today there is none to turn on",
      "privacy-first": "every protection the browser has; today there is none to turn on",
    },
    leaves: {
      "user-friendly": "Nothing",
      "privacy-first": "Nothing",
    },
    sentence: { "user-friendly": null, "privacy-first": null },
    built: false,
    reserved: true,
  },
];

// FP2: what no mode changes. Each row: the setting, its value in both modes,
// what leaves the computer, and where it is specified.
export const SAME = [
  ["`blocking.enabled`", "on", "Nothing because of the setting: a blocked request is not sent", "[The site button](ux/site-button.md#13-settings-this-specification-needs), section 13"],
  ["`search.engine`", "Qwant", "The text of a search, to Qwant, when the person presses Enter", "[The address field](ux/address-field.md#53-the-engine-is-a-setting), sections 5.3 and 5.5"],
  ["`search.suggestions`", "off", "Nothing until the person turns it on", "[The address field](ux/address-field.md#6-the-switch-for-suggestions-from-the-search-engine), section 6"],
  ["The interface itself", "sends nothing: opening a window, a tab, the settings or the address field causes no request", "Nothing", "[The UX direction](ux-direction.md#51-principles), principle 4"],
  ["Telemetry", "there is none, and no setting for it", "Nothing", "The roadmap's privacy commitments"],
  ["Crash reports", "asked about after a crash, each time", "Nothing, unless the person says yes to that one report", "[The UX direction](ux-direction.md#512-updates-and-attention), section 5.12"],
  ["The mode, and the record of the first-run screen", "kept in the profile", "Nothing: neither is reported to anyone (FR9)", "This document"],
  ["A site's own cookies while the browser is open", "kept", "A site gets its own cookies back, as in any browser", "Section 7.4"],
  ["History, bookmarks, the list of downloads", "kept", "Nothing", "Section 7.4, and FC10"],
  ["Answers to permission questions", "as #76 specifies", "Nothing because of the mode", "#76"],
  ["What a private window forgets", "the same in both modes; the four settings of the mode apply in private windows too (FP5)", "Nothing because of the mode", "[The UX direction](ux-direction.md#58-private-windows), section 5.8"],
  ["The name the browser gives to sites", "its own, honest name", "The same name in both modes", "The roadmap's privacy commitments"],
];

// FC6: the effective value of each setting: the mode's value, unless the
// person has changed that one setting by hand.
export function effective(mode, own = {}) {
  const values = {};
  for (const setting of SETTINGS) values[setting.key] = own[setting.key] ?? setting.values[mode];
  return values;
}

// FC6: the settings that differ from the mode's values.
export function changed(mode, own = {}) {
  return SETTINGS.filter((s) => own[s.key] !== undefined && own[s.key] !== s.values[mode]).map((s) => s.key);
}

// ---------- FR, FI: when the screen is shown ----------

// FI2, FI3: what the first start of a profile shows. `handover` is what the
// installer left for one account; `shipped` are the identifiers of the two
// texts that the installed browser carries; `record` is the profile's record.
export function firstStart({ account = "ana", record = null, handover = null, shipped, selfCheck = false }) {
  if (selfCheck) return { steps: [], welcome: false, why: "The window's self-check is not use by a person (FR10)" };
  if (record && record.done) return { steps: [], welcome: false, why: "The record is there (FR1)" };
  const mine = handover && handover.account === account ? handover : null;
  const termsDone = Boolean(mine && mine.terms_id === shipped.terms_id && mine.privacy_id === shipped.privacy_id);
  const modeDone = Boolean(mine && MODES.includes(mine.mode));
  const steps = [];
  if (!termsDone) steps.push("terms");
  if (!modeDone) steps.push("mode");
  let why;
  if (!handover) why = "Nothing was handed over (FI3)";
  else if (!mine) why = "The installer's answers belong to another account (FI2)";
  else if (steps.length === 0) why = "The installer asked, and this account answered (FI2)";
  else if (!termsDone && modeDone) why = "The texts handed over are not the texts this browser carries (FI4)";
  else if (termsDone && !modeDone) why = "No mode was handed over (FI4)";
  else why = "The hand-over holds neither answer (FI4)";
  return { steps, welcome: true, why, mode: modeDone ? mine.mode : null, askedBy: steps.length === 0 ? "installer" : "browser" };
}

// ---------- FN, FM, FK: the screen as a machine ----------

// FK3: the controls of each view, in the order in which they stand on the
// screen, which is the order of the Tab key. A heading holds focus when the
// view opens (FK2) and is not in the Tab cycle.
export function controls(state) {
  switch (state.view) {
    case "step1":
      return ["read-privacy", "read-terms", "quit", "accept"];
    case "privacy":
    case "terms":
      return ["text", "copy-address", "back"];
    case "step2":
      return ["modes", "compare", "quit", ...(state.steps.includes("terms") ? ["back"] : []), "start"];
    case "compare":
      return ["table", "back"];
    default:
      return [];
  }
}

export const CONTROL_NAME = {
  heading: "the heading",
  "read-privacy": `"${STRINGS.s1_read_privacy}"`,
  "read-terms": `"${STRINGS.s1_read_terms}"`,
  quit: `"${STRINGS.quit}"`,
  accept: `"${STRINGS.accept}"`,
  text: "the text",
  "copy-address": `"${STRINGS.copy_address}"`,
  back: `"${STRINGS.back}"`,
  modes: "the two modes",
  compare: `"${STRINGS.compare}"`,
  start: `"${STRINGS.start}"`,
  table: "the table",
};

export function begin({ steps = ["terms", "mode"], mode = null, shipped, address = null, today }) {
  return {
    view: steps[0] === "terms" ? "step1" : "step2",
    steps,
    focus: "heading",
    radio: 0,
    choice: mode,
    message: null,
    record: null, // FR5: what has been written to the profile
    sent: [], // FR2: what has left the computer; nothing in this model adds to it
    held: address, // FR8
    opened: null,
    shipped,
    today,
    said: null,
  };
}

function open(state, view, focus = "heading") {
  return { ...state, view, focus, message: null, said: null };
}

// FM10, FR5: the one write, at the end.
function finish(state) {
  return {
    ...state,
    view: "done",
    focus: null,
    record: {
      done: true,
      mode: state.choice,
      terms_id: state.shipped.terms_id,
      privacy_id: state.shipped.privacy_id,
      accepted_on: state.today,
      asked_by: "browser",
    },
    opened: ["the welcome page", ...(state.held ? [state.held] : [])], // FH1, FH3
  };
}

// What pressing a control does.
export function activate(state, control) {
  switch (`${state.view}/${control}`) {
    case "step1/read-privacy":
      return { ...open(state, "privacy"), from: "read-privacy" };
    case "step1/read-terms":
      return { ...open(state, "terms"), from: "read-terms" };
    case "step1/accept":
      // FN4: the next step, or the end if the installer asked for the mode.
      return state.steps.includes("mode") ? open(state, "step2") : finish(state);
    case "step1/quit":
    case "step2/quit":
      // FN10: nothing written, nothing sent, the address given at start dropped.
      return { ...state, view: "quit", focus: null, record: null, held: null };
    case "privacy/back":
    case "terms/back":
      return open(state, "step1", state.from); // FK4
    case "privacy/copy-address":
    case "terms/copy-address":
      return { ...state, said: STRINGS.address_copied };
    case "step2/compare":
      return open(state, "compare");
    case "compare/back":
      return open(state, "step2", "compare"); // FK4
    case "step2/back":
      return open(state, "step1"); // FM9: the choice is kept
    case "step2/start":
      if (!state.choice) {
        // FM8: say what is missing, and go to it. Nothing is greyed.
        return { ...state, message: STRINGS.no_choice, said: STRINGS.no_choice, focus: "modes", radio: 0 };
      }
      return finish(state);
    default:
      return state;
  }
}

// Section 10.1: one key.
export function press(state, key) {
  const order = controls(state);
  if (order.length === 0) return state;
  const at = order.indexOf(state.focus); // -1 on the heading
  switch (key) {
    case "Tab":
    case "Shift+Tab": {
      const step = key === "Tab" ? 1 : -1;
      const next = at === -1 ? (step === 1 ? 0 : order.length - 1) : (at + step + order.length) % order.length;
      const focus = order[next];
      // FK3: into the group: the chosen mode, or the first if none is chosen.
      const radio = focus === "modes" ? Math.max(0, MODES.indexOf(state.choice)) : state.radio;
      return { ...state, focus, radio };
    }
    case "Down":
    case "Right":
    case "Up":
    case "Left": {
      if (state.focus !== "modes") return state; // in a text, the arrows scroll
      const step = key === "Down" || key === "Right" ? 1 : -1;
      const radio = (state.radio + step + MODES.length) % MODES.length;
      return { ...state, radio, choice: MODES[radio], message: null }; // Section 10.1: moving chooses
    }
    case "Space":
      if (state.focus === "modes") return { ...state, choice: MODES[state.radio], message: null };
      if (state.focus === "text" || state.focus === "table" || state.focus === "heading") return state;
      return activate(state, state.focus);
    case "Enter":
      // FN3: there is no default button. Enter presses the button that has focus.
      if (["heading", "modes", "text", "table"].includes(state.focus)) return state;
      return activate(state, state.focus);
    case "Escape":
      // Section 10.1: back out of a view that was opened from a step; nothing on a step.
      if (state.view === "privacy" || state.view === "terms" || state.view === "compare") return activate(state, "back");
      return state;
    case "Close":
      // The window's own close button, or the system's key for it (FN10).
      // From any view: the same as "Quit".
      return { ...state, view: "quit", focus: null, record: null, held: null };
    default:
      return state;
  }
}

export function run(state, keys) {
  return keys.reduce((s, key) => press(s, key), state);
}

// ---------- FC: changing the mode later, and closing ----------

// FC2 to FC6: switching the mode in the settings.
export function switchMode({ mode, own = {} }, to) {
  const lost = changed(mode, own);
  const asks = to === "privacy-first" || lost.length > 0; // FC4, FC6
  const reasons = [];
  if (to === "privacy-first") reasons.push("it leads to deleting at the next close");
  if (lost.length > 0) reasons.push(`it puts back ${lost.length === 1 ? "a setting" : "settings"} the person changed`);
  return {
    asks,
    reasons,
    deletedNow: "nothing", // FC3
    reloaded: "no page", // FC5
    after: { mode: to, own: {} }, // FC6: the mode's own values, all of them
    values: effective(to, {}),
    putBack: lost,
  };
}

// FC8 to FC10: what closing the browser deletes. `data` is a list of
// { site, inside } where `inside` names the site an embedded site was shown in.
export function atClose({ mode, own = {}, keep = [] }, data) {
  const clear = effective(mode, own)["site_data.clear_on_close"] === "on";
  return data.map((item) => {
    if (!clear) return { ...item, deleted: false, why: "Nothing is deleted at close" };
    if (item.inside) return { ...item, deleted: true, why: "The list keeps a site's own data, not that of sites shown inside it (FC8)" };
    if (keep.includes(item.site)) return { ...item, deleted: false, why: "On the list of sites to keep (FC8)" };
    return { ...item, deleted: true, why: "Not on the list of sites to keep" };
  });
}
