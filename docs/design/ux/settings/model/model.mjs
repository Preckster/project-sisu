// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A model of the rules of ../../settings.md. It is a throwaway: see README.md.
// Each part is marked with the rules it carries out.

import {
  STRINGS as FIRST_RUN,
  MODES,
  MODE_NAME,
  SETTINGS as MODE_SETTINGS,
  effective,
  switchMode,
} from "../../../first-run/model/model.mjs";
import { text as own, defaults as checkDefaults, requestsOfOneCheck, EXAMPLE_INDEX, PLATFORMS } from "../../../own-requests/model/model.mjs";
import { STRINGS as PROMPTS, DEFAULTS as PROMPT_DEFAULTS, KIND_ORDER, TAKE_BACK_WEEKS } from "../../permission-prompts/model/model.mjs";

export { MODES, MODE_NAME, FIRST_RUN, PROMPTS, PROMPT_DEFAULTS, checkDefaults };
export const ownText = own;

/** Rule UO2 of own requests: the defaults of the two checks in a release made today, the same in both modes. */
export const CHECKS_TODAY = checkDefaults(MODES[0]);

export const fill = (text, values = {}) => text.replace(/\{(\w+)\}/g, (whole, key) => (key in values ? String(values[key]) : whole));

// ---------- EX: every word that is this document's own ----------

export const FILE = "fixed-settings.json"; // EA1

export const STRINGS = {
  title: "Settings",
  search_label: "Search settings",
  search_one: "1 setting matches “{text}”.",
  search_many: "{n} settings match “{text}”.",
  search_none: "No setting matches “{text}”.",
  filter_leaves: "Show the settings that can send something from this computer",
  filter_heading: "Settings that can send something from this computer",
  cat_general: "General",
  cat_privacy: "Privacy and protection",
  cat_search: "Search",
  cat_appearance: "Appearance",
  cat_keyboard: "Keyboard",
  cat_accessibility: "Accessibility",
  cat_about: "About",
  cat_list: "Categories",
  on: "On",
  off: "Off",
  changed_mark: "Changed by you",
  put_back: "Put back",
  put_back_name: "Put back: {name}",
  remove_name: "Remove {entry}",
  cancel: "Cancel",
  remove_all: "Remove all",
  as_system: "The same as the system",
  fixed_line: `Fixed in the file ${FILE} beside the program. It cannot be changed here.`,
  fixed_unread: `An entry of the file ${FILE} is not used: {name}.`,
  fixed_unread_file: `The file ${FILE} could not be read and is not used.`,
  fixed_no_check: "This copy does not check for updates.",
  private_line: "Settings are the same in every window. A change you make here is kept after this private window is closed.",
  pages_line: "Pages that are open follow this after they are reloaded.",

  g_start: "When the browser starts",
  startup_name: "When the browser starts, open",
  startup_new: "A new tab",
  startup_last: "The tabs of last time",
  startup_says: "Sets what the browser opens when you start it; with the tabs of last time, their pages are loaded again, so those sites are contacted at every start.",
  startup_note: "After an update or a crash your tabs come back, whichever is chosen.",
  g_default: "Default browser",
  default_says: "The default browser is the one that opens when you click a link in another program.",
  default_yes: "This is your default browser.",
  default_no: "This is not your default browser.",
  default_button: "Make this the default browser",
  default_system: "The system's own settings open, and you choose there.",
  g_downloads: "Downloads",
  downloads_name: "Save downloaded files in",
  downloads_says: "Files you download are saved in this folder.",
  downloads_change: "Choose a folder",
  g_newtab: "New tab page",
  newtab_name: "Show how much was blocked",
  newtab_says: "The new tab page shows one line that counts the requests blocked in the last 7 days, counted on this computer and sent nowhere.",

  mode_uf_on: "User-friendly is on. Cookies and site data are kept when you close the browser.",
  mode_pf_on: "Privacy first is on. Cookies and site data are deleted when you close the browser, except for the sites to keep.",
  mode_pages: "Pages that are open follow the new mode fully after they are reloaded.",
  q_pf_heading: "Switch to Privacy first?",
  q_close_body:
    "Nothing is deleted now. When you next close the browser, cookies and site data of every site are deleted, and you are signed out of every site. To stay signed in to a site, add it to “Sites to keep” before you close the browser.",
  q_pf_yes: "Switch to Privacy first",
  q_uf_heading: "Switch to User-friendly?",
  q_uf_yes: "Switch to User-friendly",
  q_put_back: "These settings, which you changed by hand, will follow the mode again: {settings}.",
  g_sets: "What this mode sets",
  third_says: "Decides whether a site shown inside another site, such as an embedded video, can keep cookies there.",
  close_says: "Decides whether what sites have stored is deleted every time you close the browser, which signs you out of them.",
  q_close_heading: "Delete cookies and site data at every close?",
  q_close_yes: "Delete at every close",
  http_says: "Decides whether a page without encryption opens at once or only after you agree.",
  g_keep: "Sites to keep",
  keep_says: "Cookies and site data of these sites are kept when the rest is deleted at close; what other sites shown inside them have stored is not.",
  keep_unused: "This list is used only while cookies and site data are deleted at close.",
  keep_empty: "No site is on this list.",
  keep_removed: "{site} will be signed out when you next close the browser, unless you add it again before then.",
  add_site: "Add a site",
  add_field: "Site name, such as example.org",
  add_bad: "“{text}” is not the name of a site.",
  q_keep_all_heading: "Remove all {n} sites from “Sites to keep”?",
  q_keep_all_body: "While cookies and site data are deleted at close, these sites will be signed out when you next close the browser.",
  blocking_name: "Block ads and trackers",
  blocking_says: "Requests to known advertising and tracking services are not sent, except on the sites listed below.",
  offsites_name: "Sites where blocking is off",
  offsites_says: "On these sites nothing is blocked, so their advertising and tracking services are contacted; you turned blocking off for them in the panel of the site button.",
  offsites_empty: "Blocking is not off for any site.",
  q_offsites_all_heading: "Remove all {n} sites from “Sites where blocking is off”?",
  q_offsites_all_body: "Blocking will be on again on these sites. Pages that are open follow this after they are reloaded.",
  lists_failed: "The lists could not be updated since {date}.",
  g_clear: "Clear what has been stored",
  clear_name: "Clear data",
  clear_says: "Deletes, now, what you choose in the question that opens.",
  clear_q_heading: "Clear what?",
  clear_sites: "Cookies and site data of every site",
  clear_sites_note: "You will be signed out of every site, the sites on “Sites to keep” included. Open pages will be reloaded.",
  clear_history: "History",
  clear_history_note: "The list of the pages you have visited.",
  clear_downloads: "The list of downloads",
  clear_downloads_note: "The files themselves stay where they are.",
  clear_untouched: "Bookmarks, settings and your answers to sites are not touched.",
  clear_none: "Choose what to clear.",
  clear_yes: "Clear",
  clear_done: "Cleared.",
  g_perm: "What sites may ask for",
  perm_ask: "Sites ask first",
  perm_block: "No site may ask",
  perm_says: "Decides whether a site may ask to {what}; with “No site may ask”, every request is refused without a question.",
  takeback_name: "Take back an allowance that has not been used for",
  takeback_value: "{n} weeks",
  takeback_says: "An “Always allow” that has not been used for this long is taken back, and the site has to ask again.",
  answers_name: "Your answers to sites",
  answers_says: "Every site you have answered with “Always allow” or “Block”, with what it asked for.",
  answers_empty: "You have not given any site a lasting answer.",
  answers_unused: "Not used while no site may ask for this.",
  q_answers_all_heading: "Remove all {n} answers?",
  q_answers_all_body: "Sites you blocked will be able to ask again, and sites you allowed will have to ask again.",

  g_engine: "Search engine",
  engine_says: "What you type in the address field that is not an address is sent to this search engine when you press Enter.",

  theme_name: "Colours",
  theme_light: "Light",
  theme_dark: "Dark",
  theme_says: "Sets the colours of the browser's own windows; pages are told whether light or dark is in use, so that they can match.",
  text_name: "Text size of the browser's own windows",
  text_says: "Makes the text of tabs, menus, panels and the browser's own pages larger, on top of the size the system sets; it does not change web pages.",
  bar_name: "Show the bookmarks bar",
  bar_newtab: "On the new tab page only",
  bar_always: "Always",
  bar_says: "The bookmarks bar is a row of your bookmarks under the toolbar.",

  keys_name: "Commands and their keys",
  keys_says: "Every command of the browser with the keys that carry it out; a key you change works at once, in every window.",
  key_change: "Change",
  key_add: "Add a key",
  key_press: "Press the new keys, or Escape to cancel.",
  key_taken: "{keys} is used by “{command}”.",
  key_take: "Use it here instead",
  key_bad: "{keys} cannot be used: a key needs Ctrl or Alt with it, or must be a function key.",
  key_system: "{keys} is kept by the system.",
  key_fixed: "These keys cannot be changed: Settings itself is used with them.",
  key_none: "No key",

  motion_name: "Motion",
  motion_reduce: "Reduce motion",
  motion_says: "With less motion, the browser's own windows do not slide or fade, and what shows that a page is loading stands still; web pages are not changed.",
  focus_name: "Stronger focus outline",
  focus_says: "Draws a thicker outline, in two colours, around the control that the keyboard is on, in the browser's own windows.",
  contrast_name: "Contrast",
  contrast_high: "High contrast",
  contrast_says: "Draws the browser's own windows in high-contrast colours, also when the system does not ask for them; web pages are not changed.",
  zoom_name: "Zoom for web pages",
  zoom_says: "Opens every web page larger or smaller by this much; a page can work out that it is zoomed.",

  g_version: "This version",
  whatsnew_name: "What is new in this version",
  whatsnew_says: "Lists what changed in this version; it comes with the browser, and opening it fetches nothing.",
  g_texts: "Terms and privacy",
  terms_says: "The terms of use of this browser, in every version, with the one you accepted marked.",
  privacy_says: "The privacy notice of this browser, in every version, with the one you were shown marked.",
  versions_heading: "Versions",
  versions_from: "Applies from {date}",
  versions_accepted: "You accepted this version on {date}.",
  versions_shown: "You were shown this version on {date}.",
  versions_installer: "in the installer",
  versions_read: "Read",
  g_licences: "Licences",
  licences_name: "Licences and notices",
  licences_says: "The licences and notices of every part of this browser, and the address of its source code.",
  g_report: "Problems",
  report_name: "Report a problem",
  report_says: "Opens a report that you can read in full before anything is sent.",

  reset_button: "Put all settings back",
  reset_q_heading: "Put all settings back?",
  reset_q_changes: "These settings will change:",
  reset_q_none: "No other setting has been changed.",
  reset_row: "{name}: “{from}” becomes “{to}”.",
  reset_keys: "Keyboard: {n} commands get their own keys back.",
  reset_warn_close: "Cookies and site data will again be deleted when you close the browser, and you will be signed out of every site that is not on “Sites to keep”.",
  reset_warn_updates: "This browser will again ask its makers' server about once a day whether there is a newer version.",
  reset_warn_lists: "This browser will again ask its makers' server about once a day for newer blocking lists.",
  reset_warn_engine: "What you search for will be sent to {engine}.",
  reset_warn_tabs: "The pages of your tabs will be loaded again at every start.",
  reset_box: "Also put back the text size and the settings under Accessibility",
  reset_untouched:
    "Not touched: your protection mode ({mode}), history, bookmarks, downloads, passwords, cookies and what sites have stored, your answers to sites, and the lists “Sites to keep” and “Sites where blocking is off”.",
  reset_fixed: `Settings that are fixed in the file ${FILE} stay as they are.`,
  reset_checks: "The two checks under About and under Privacy and protection stay as you set them.",
  reset_check_updates: "The check for updates under About stays as you set it.",
  reset_check_lists: "The updating of the blocking lists under Privacy and protection stays as you set it.",
  reset_yes: "Put all back",
  reset_nothing: "Nothing to put back: no setting has been changed.",
  reset_done: "The settings were put back.",
  reset_none_done: "Nothing was put back.",
  reset_undo: "Undo",
  reset_undone: "Your settings are as they were before.",

  new_heading: "Two new settings",
  new_intro:
    "This version can check for updates and for newer blocking lists by itself. Neither is on unless you turn it on. You find both again in Settings, under About and under Privacy and protection.",
  new_done: "Done",

  none_language: "This browser is in English only for now, so it has no language setting.",
  none_telemetry: "This browser has no telemetry, so there is no setting for it.",
  none_account: "This browser has no account and no sync.",
  none_crash: "A crash report is sent only if you say yes after a crash, each time; there is no setting for it.",
  none_tabs: "Tabs are along the top; there is no setting for where they are.",
  none_extensions: "This browser has no extensions yet.",
  none_passwords: "This browser has no password manager yet.",
  none_video: "This browser cannot play protected video yet.",
};

// The strings are written here with the quotation marks that a keyboard has, as in the
// other specifications.
for (const name of Object.keys(STRINGS)) STRINGS[name] = STRINGS[name].replace(/[“”]/g, '"');

// Where each string of this document stands (EX1).
export const STRING_USE = {
  title: "The tab's title and the page's heading",
  search_label: "The search field: its name, and its words while it is empty",
  search_one: "Above the results, and said without moving focus (EF5)",
  search_many: "The same, for any other number",
  search_none: "In the place of the results when nothing matches (EF6)",
  filter_leaves: "Button under the search field (EF11)",
  filter_heading: "Heading of the view that the button opens",
  cat_general: "The list of categories, and the heading of the category",
  cat_privacy: "The same",
  cat_search: "The same",
  cat_appearance: "The same",
  cat_keyboard: "The same",
  cat_accessibility: "The same",
  cat_about: "The same",
  cat_list: "The name of the list of categories, for a screen reader (ED1)",
  on: "A switch that is on (EE7)",
  off: "A switch that is off",
  changed_mark: "Beside a setting that differs from its usual value (EE9)",
  put_back: "Button beside that mark",
  put_back_name: "The name of that button for a screen reader, with the name of its setting (ED4)",
  remove_name: "The name of a \"Remove\" button for a screen reader, with the site or the answer of its row (ED4)",
  cancel: "Every question, the answer that changes nothing",
  remove_all: "Under each of the three lists, when it has an entry",
  as_system: "First value of Colours, Motion and Contrast",
  fixed_line: "Under a setting that the file fixes (EA4)",
  fixed_unread: "About, under the version, once for each entry of the file that is not used (EA2)",
  fixed_unread_file: "The same place, when the file is not in the form of EA1",
  fixed_no_check: "Under the switch for updates, in the place of its line for \"off\", where the file fixes it to off (EA4, EA5)",
  private_line: "Top of the page, in a private window (EL8)",
  pages_line: "Under the switch for blocking, after it was changed (EP6)",
  g_start: "General, first group",
  startup_name: "General: the name of `startup.open`",
  startup_new: "Its first value",
  startup_last: "Its second value",
  startup_says: "Its sentence",
  startup_note: "A second line under it",
  g_default: "General, second group",
  default_says: "The sentence of that group",
  default_yes: "The line, when the system says so",
  default_no: "The line, when it does not",
  default_button: "Button beside the line `default_no`",
  default_system: "The button's description, where the system does not let a program make itself the default (EG3)",
  g_downloads: "General, third group",
  downloads_name: "The name of `downloads.folder`; the folder's path stands beside it",
  downloads_says: "Its sentence",
  downloads_change: "Button; it opens the system's dialog for choosing a folder",
  g_newtab: "General, fourth group",
  newtab_name: "The name of `new_tab.blocked_count`",
  newtab_says: "Its sentence",
  mode_uf_on: "Under the two modes, after a switch to User-friendly",
  mode_pf_on: "The same, after a switch to Privacy first",
  mode_pages: "Under that line, after any switch (EP3)",
  q_pf_heading: "The question before a switch to Privacy first (EP2)",
  q_close_body: "That question, and the question before deleting at close is turned on by hand (EP4)",
  q_pf_yes: "That question, the answer that switches",
  q_uf_heading: "The question before a switch to User-friendly while a setting of the mode carries the mark of a change made by hand",
  q_uf_yes: "That question, the answer that switches",
  q_put_back: "Both questions, when a setting that was changed by hand will follow the mode again (EP2)",
  g_sets: "Privacy and protection, second group",
  third_says: "The sentence of `cookies.third_party`",
  close_says: "The sentence of `site_data.clear_on_close`",
  q_close_heading: "The question before deleting at close is turned on by hand (EP4)",
  q_close_yes: "That question, the answer that turns it on",
  http_says: "The sentence of `connections.https_only`",
  g_keep: "Privacy and protection, third group, and the name of the list",
  keep_says: "Its sentence",
  keep_unused: "Under it, while nothing is deleted at close",
  keep_empty: "In the place of the rows, when the list is empty",
  keep_removed: "Said, and shown under the list, after a site was removed from it while cookies and site data are deleted at close (EP5)",
  add_site: "Button under the list",
  add_field: "The name of the field that the button opens",
  add_bad: "Under the field, when what was typed is not a site name",
  q_keep_all_heading: "The question before the whole list is emptied",
  q_keep_all_body: "That question",
  blocking_name: "The name of `blocking.enabled`",
  blocking_says: "Its sentence",
  offsites_name: "The name of the list `blocking.off_for_sites`",
  offsites_says: "Its sentence",
  offsites_empty: "In the place of the rows, when the list is empty",
  q_offsites_all_heading: "The question before the whole list is emptied",
  q_offsites_all_body: "That question",
  lists_failed: "Under the date of the lists, after 14 days in which no check ended with the lists that the index names in use, unless it names older ones (EP7; changed with the blocker's lists, #222)",
  g_clear: "Privacy and protection, fifth group",
  clear_name: "Button",
  clear_says: "The sentence beside the button",
  clear_q_heading: "The question that the button opens (EP8)",
  clear_sites: "That question, first box",
  clear_sites_note: "Under the first box",
  clear_history: "Second box",
  clear_history_note: "Under the second box",
  clear_downloads: "Third box",
  clear_downloads_note: "Under the third box",
  clear_untouched: "Under the boxes",
  clear_none: "Shown and said when “Clear” is pressed with no box ticked",
  clear_yes: "The answer that clears",
  clear_done: "Said afterwards",
  g_perm: "Privacy and protection, sixth group",
  perm_ask: "First value of each kind",
  perm_block: "Second value of each kind",
  perm_says: "The sentence of each kind; {what} is the kind's row in the panel, in lower case",
  takeback_name: "The name of `permissions.take_back_after_weeks`",
  takeback_value: "Its three values",
  takeback_says: "Its sentence",
  answers_name: "The name of the list of answers",
  answers_says: "Its sentence",
  answers_empty: "In the place of the rows, when the list is empty",
  answers_unused: "In a row that says \"always allowed\", while its kind is set to \"No site may ask\" (EP9)",
  q_answers_all_heading: "The question before the whole list is emptied",
  q_answers_all_body: "That question",
  g_engine: "Search: the group, and the name of `search.engine`",
  engine_says: "Its sentence",
  theme_name: "The name of `appearance.theme`",
  theme_light: "Its second value",
  theme_dark: "Its third value",
  theme_says: "Its sentence",
  text_name: "The name of `appearance.text_size`",
  text_says: "Its sentence",
  bar_name: "The name of `appearance.bookmarks_bar`",
  bar_newtab: "Its first value",
  bar_always: "Its second value",
  bar_says: "Its sentence",
  keys_name: "Keyboard: the name of the list",
  keys_says: "Its sentence",
  key_change: "Button beside a key",
  key_add: "Button at the end of a command's keys",
  key_press: "In the row, while it waits for the new keys (EK2)",
  key_taken: "In the row, when the keys belong to another command (EK4)",
  key_take: "Button beside that line",
  key_bad: "In the row, when the keys are not of a kind that can be used (EK3)",
  key_system: "In the row, when the system keeps the keys (EK5)",
  key_fixed: "Beside a command whose keys are fixed (EK6)",
  key_none: "In the place of the keys, for a command that has none",
  motion_name: "The name of `accessibility.motion`",
  motion_reduce: "Its second value",
  motion_says: "Its sentence",
  focus_name: "The name of `accessibility.strong_focus`",
  focus_says: "Its sentence",
  contrast_name: "The name of `accessibility.contrast`",
  contrast_high: "Its second value",
  contrast_says: "Its sentence",
  zoom_name: "The name of `accessibility.zoom`",
  zoom_says: "Its sentence",
  g_version: "About, first group",
  whatsnew_name: "Button; it opens the list in place",
  whatsnew_says: "The sentence beside it",
  g_texts: "About, second group",
  terms_says: "The sentence beside the button that opens the terms",
  privacy_says: "The sentence beside the button that opens the privacy notice",
  versions_heading: "Above the list of versions of each text (EB4)",
  versions_from: "In a row of that list",
  versions_accepted: "In the row of the terms that the record names",
  versions_shown: "In the row of the privacy notice that the record names",
  versions_installer: "After the date, in brackets, when the installer asked",
  versions_read: "Button in each row",
  g_licences: "About, third group",
  licences_name: "Button; it opens the page of licences",
  licences_says: "The sentence beside it",
  g_report: "About, fourth group",
  report_name: "Button; it opens the report of #77",
  report_says: "The sentence beside it",
  reset_button: "Under the list of categories (ER2)",
  reset_q_heading: "The question (ER4)",
  reset_q_changes: "Above the rows of the question",
  reset_q_none: "In the place of the rows, when the question lists nothing: only settings of the box were changed, or only a check that is off by default (EU6)",
  reset_row: "One row for each setting that will change",
  reset_keys: "One row for all keys that were changed",
  reset_warn_close: "Under the row of `site_data.clear_on_close`, when it goes back to deleting",
  reset_warn_updates: "Under the row of `updates.automatic`, when it goes back to on",
  reset_warn_lists: "Under the row of `blocking.update_lists`, when it goes back to on",
  reset_warn_engine: "Under the row of `search.engine`",
  reset_warn_tabs: "Not used today: the usual value of `startup.open` loads nothing. Kept for the day that changes",
  reset_box: "A box, not ticked, when one of those settings has been changed (ER6)",
  reset_untouched: "Under the rows, always",
  reset_fixed: "Under that, when the file fixes a setting",
  reset_checks: "Under that, where both checks are off by default in this profile, shown in this copy and not fixed by the file (EU6)",
  reset_check_updates: "In its place, where that holds of the check for updates alone (EU6)",
  reset_check_lists: "In its place, where that holds of the updating of the lists alone, as in a copy that has no switch for updates (EU6)",
  reset_yes: "The answer that puts back",
  reset_nothing: "Said, and shown beside the button, when nothing has been changed (ER7)",
  reset_done: "Shown beside the button and said, afterwards",
  reset_none_done: "The same, when the question listed nothing and the box was left as it was (ER8)",
  reset_undo: "Button beside the line `reset_done` (ER8)",
  reset_undone: "Said after “Undo”",
  new_heading: "Heading of the view of section 9",
  new_intro: "Under that heading",
  new_done: "Button under the two switches",
  none_language: "After the line that says how many were found, for a search about languages (EF7)",
  none_telemetry: "The same, about telemetry",
  none_account: "The same, about an account or sync",
  none_crash: "The same, about crash reports",
  none_tabs: "The same, about where the tabs are",
  none_extensions: "The same, about extensions",
  none_passwords: "The same, about passwords",
  none_video: "The same, about protected video",
};

// Words that belong to another specification and are shown here as they stand there.
// The address field's are not in its model; examples.mjs looks them up in its document.
export const ADDRESS_FIELD = {
  sugg_label: "Show suggestions from {engine} as you type",
  sugg_says: "Each letter you type in the address field is sent to {engine} as you type it, before you press Enter.",
  sugg_what: "What is sent",
  sugg_sent: "Sent to {engine}: the text in the address field, each time it changes while you type. As with any connection, {engine} also sees your IP address and the name and version of this browser.",
  sugg_not_sent:
    "Not sent: cookies, or anything else that identifies you or this copy of the browser; the page you are on; your history, bookmarks or open tabs; anything you type in a private window; text that looks like an address or the path of a file, from its first dot, slash or colon on; text with an @ sign in it; text you paste, until you type after it.",
  sugg_none: "{engine} does not offer suggestions.",
  sugg_changed: "Turned off because the search engine changed.",
};

// ---------- EL3: the seven categories, in the order of the UX direction ----------

export const CATEGORIES = [
  ["general", STRINGS.cat_general],
  ["privacy", STRINGS.cat_privacy],
  ["search", STRINGS.cat_search],
  ["appearance", STRINGS.cat_appearance],
  ["keyboard", STRINGS.cat_keyboard],
  ["accessibility", STRINGS.cat_accessibility],
  ["about", STRINGS.cat_about],
];
export const CATEGORY_NAME = Object.fromEntries(CATEGORIES);

// ---------- Who asks for each thing ----------

const DIRECTION = (anchor, words) => `[the UX direction](../ux-direction.md#${anchor}), ${words}`;
const FIRST = (anchor, words) => `[the first-run screen](../first-run.md#${anchor}), ${words}`;
const OWN = (anchor, words) => `[own requests](../own-requests.md#${anchor}), ${words}`;
const BUTTON = (anchor, words) => `[the site button](site-button.md#${anchor}), ${words}`;
const PROMPT = (anchor, words) => `[permission prompts](permission-prompts.md#${anchor}), ${words}`;
const FIELD = (anchor, words) => `[the address field](address-field.md#${anchor}), ${words}`;

const NOTHING = "Nothing";
const modeSetting = (key) => MODE_SETTINGS.find((s) => s.key === key);
const leavesOfMode = (key) =>
  MODES.map((mode) => `${MODE_NAME[mode]}: ${modeSetting(key).leaves[mode].replace(/^Nothing to the makers\. |^Nothing\. /, "").replace(/^[A-Z]/, (c) => c.toLowerCase())}`).join(". ") + ". Nothing to the makers, in either";
const WHAT = { location: "use your location", camera: "use your camera", microphone: "use your microphone", notifications: "show notifications", clipboard: "read your clipboard" };
const PERM_KEY = { location: "permissions.location", camera: "permissions.camera", microphone: "permissions.microphone", notifications: "permissions.notifications", clipboard: "permissions.clipboard_read" };
export const ZOOMS = [50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200, 250, 300];
export const TEXT_SIZES = [100, 125, 150, 200];
export const ENGINE = "Qwant";

// ---------- EL4, EE: the tree. One entry for each thing a category shows ----------
//
// kind      setting (one stored value), list (a stored list), action (a button),
//           line (a fact that is shown), page (a page or view that opens)
// control   switch, choice, folder, list, button, line, keys
// says      the one sentence (EE2); `borrowed` names the specification whose words it is
// values    [stored value, words on the page]
// def       the usual value, for each mode (EE4)
// leaves    what leaves the computer because of it (EE3); NOTHING if nothing does
// asked     the specification that asks for it (EL4)
// when      a condition under which it is shown at all (EE10); hidden: not in any build yet
// words     other words that find it (EF4)
// back      what "Put all settings back" does with it (ER3): usual, mode, access, checks, kept, none
export const ITEMS = [
  // General
  {
    id: "startup.open", cat: "general", group: STRINGS.g_start, kind: "setting", control: "choice",
    name: STRINGS.startup_name, says: STRINGS.startup_says, extra: [STRINGS.startup_note], always: [STRINGS.startup_note],
    values: [["new_tab", STRINGS.startup_new], ["last_tabs", STRINGS.startup_last]], def: "new_tab",
    leaves: "With “A new tab”: nothing. With “The tabs of last time”: the pages of those tabs are asked for again from their sites when the browser starts",
    asked: DIRECTION("53-the-tab-model", "section 5.3: “whether an ordinary start reopens yesterday's tabs is a setting”; section 5.9, “start-up”"),
    words: ["startup", "start-up", "launch", "session", "restore", "reopen", "homepage", "home"], back: "usual",
  },
  {
    id: "default browser", cat: "general", group: STRINGS.g_default, kind: "line", control: "line",
    name: STRINGS.g_default, says: STRINGS.default_says, extra: [STRINGS.default_yes, STRINGS.default_no, STRINGS.default_button],
    leaves: NOTHING, asked: DIRECTION("59-settings", "section 5.9, “default browser”, and section 4.1: “it stays available in settings”"),
    words: ["links"], back: "none",
  },
  {
    id: "downloads.folder", cat: "general", group: STRINGS.g_downloads, kind: "setting", control: "folder",
    name: STRINGS.downloads_name, says: STRINGS.downloads_says, extra: [STRINGS.downloads_change],
    values: [["a folder", "the folder's path"]], def: "the system's folder for downloads, for this account", free: true,
    leaves: NOTHING, asked: DIRECTION("59-settings", "section 5.9, “downloads folder”"),
    words: ["directory", "location", "save", "where"], back: "usual",
  },
  {
    id: "new_tab.blocked_count", cat: "general", group: STRINGS.g_newtab, kind: "setting", control: "switch",
    name: STRINGS.newtab_name, says: STRINGS.newtab_says, values: [["on", STRINGS.on], ["off", STRINGS.off]], def: "on",
    leaves: NOTHING, asked: DIRECTION("55-the-new-tab-page", "section 5.5: the line “can be hidden”"), when: "when the new tab page has that line, which waits for the blocker",
    words: ["count", "counter", "statistics", "hide"], back: "usual",
  },
  // Privacy and protection
  {
    id: "protection.mode", cat: "privacy", group: FIRST_RUN.mode_group, kind: "setting", control: "choice",
    name: FIRST_RUN.mode_group, borrowed: "first-run",
    says: `${FIRST_RUN.uf_1} ${FIRST_RUN.uf_2} ${FIRST_RUN.uf_3} ${FIRST_RUN.pf_1} ${FIRST_RUN.pf_2} ${FIRST_RUN.pf_3} ${FIRST_RUN.pf_warning}`,
    values: MODES.map((mode) => [mode, MODE_NAME[mode]]), def: { "user-friendly": "user-friendly", "privacy-first": "privacy-first" }, noUsual: true,
    extra: [STRINGS.mode_uf_on, STRINGS.mode_pf_on, STRINGS.mode_pages],
    leaves: NOTHING, asked: FIRST("81-the-rules", "rules FC1 to FC5 and FM11; [the site button](site-button.md#54-blocking), “Change mode”"),
    words: ["strict", "level", "tracking protection"], back: "kept",
  },
  {
    id: "cookies.third_party", cat: "privacy", group: STRINGS.g_sets, kind: "setting", control: "choice",
    name: FIRST_RUN.cmp_embedded, says: STRINGS.third_says,
    values: [["partitioned", FIRST_RUN.cmp_embedded_uf], ["blocked", FIRST_RUN.cmp_embedded_pf]], def: modeSetting("cookies.third_party").values,
    leaves: leavesOfMode("cookies.third_party"), sites: true,
    asked: FIRST("81-the-rules", "rule FC6 and section 15"), when: "only in a build in which a test shows both values (rule FP4 of the first-run screen)",
    words: ["third-party", "third party", "tracking", "iframe", "cross-site"], back: "mode",
  },
  {
    id: "site_data.clear_on_close", cat: "privacy", group: STRINGS.g_sets, kind: "setting", control: "choice",
    name: FIRST_RUN.cmp_close, says: STRINGS.close_says,
    values: [["off", FIRST_RUN.cmp_close_uf], ["on", FIRST_RUN.cmp_close_pf]], def: modeSetting("site_data.clear_on_close").values,
    leaves: leavesOfMode("site_data.clear_on_close"), sites: true,
    asked: FIRST("81-the-rules", "rule FC6 and section 15; [the UX direction](../ux-direction.md#59-settings), “what to clear and when”"), when: "as above",
    words: ["signed out", "sign out", "log out", "logout", "exit", "quit", "clear", "delete"], back: "mode",
  },
  {
    id: "connections.https_only", cat: "privacy", group: STRINGS.g_sets, kind: "setting", control: "choice",
    name: FIRST_RUN.cmp_http, says: STRINGS.http_says,
    values: [["off", FIRST_RUN.cmp_http_uf], ["on", FIRST_RUN.cmp_http_pf]], def: modeSetting("connections.https_only").values,
    leaves: leavesOfMode("connections.https_only"), sites: true,
    asked: FIRST("81-the-rules", "rule FC6 and section 15"), when: "as above",
    words: ["https", "http", "ssl", "tls", "secure", "insecure", "padlock"], back: "mode",
  },
  {
    id: "fingerprinting.protection", cat: "privacy", group: STRINGS.g_sets, kind: "setting", control: "choice",
    name: "(no words yet)", says: "", values: [["standard", ""], ["strict", ""]], def: modeSetting("fingerprinting.protection").values,
    leaves: NOTHING, asked: FIRST("73-the-rules", "rule FP6"), hidden: "not shown until there is a protection to describe (rule FP6 of the first-run screen)", back: "mode",
  },
  {
    id: "site_data.keep_for_sites", cat: "privacy", group: STRINGS.g_keep, kind: "list", control: "list",
    name: STRINGS.g_keep, says: STRINGS.keep_says, extra: [STRINGS.keep_unused, STRINGS.add_site], def: "empty",
    leaves: "Nothing to the makers. On a later visit a site on the list gets its own cookies back",
    sites: true, asked: FIRST("81-the-rules", "rule FC8"), words: ["exceptions", "stay signed in", "whitelist", "allow list"], back: "kept",
  },
  {
    id: "blocking.enabled", cat: "privacy", group: FIRST_RUN.cmp_blocking, kind: "setting", control: "switch",
    name: STRINGS.blocking_name, says: STRINGS.blocking_says, extra: [STRINGS.pages_line],
    values: [["on", STRINGS.on], ["off", STRINGS.off]], def: "on",
    leaves: "On: nothing because of the setting; a blocked request is not sent. Off: requests to advertising and tracking services are sent to those services, as in a browser without blocking",
    sites: true, asked: BUTTON("13-settings-this-specification-needs", "section 13, and “Open settings” in its section 5.4"), when: "when the browser has a blocker",
    words: ["adblock", "ad blocker", "advertising", "adverts", "shields", "blocker"], back: "usual",
  },
  {
    id: "blocking.off_for_sites", cat: "privacy", group: FIRST_RUN.cmp_blocking, kind: "list", control: "list",
    name: STRINGS.offsites_name, says: STRINGS.offsites_says, def: "empty",
    leaves: "Nothing to the makers. On the sites of the list, requests to advertising and tracking services are sent to those services",
    sites: true, asked: BUTTON("71-the-rules", "rule SW9 and section 13"), when: "when the browser has a blocker", words: ["exceptions", "whitelist", "allow list"], back: "kept",
  },
  {
    id: "blocking.update_lists", cat: "privacy", group: FIRST_RUN.cmp_blocking, kind: "setting", control: "switch",
    name: own("lists_switch"), says: own("lists_note"), borrowed: "own-requests",
    extra: [own("lists_date"), own("lists_off"), STRINGS.lists_failed],
    values: [["on", STRINGS.on], ["off", STRINGS.off]], def: CHECKS_TODAY["blocking.update_lists"], check: true,
    leaves: "On: about once a day, a request for the index and, when there are newer lists, for the lists file, to the makers' host, which sees the internet address and the time. Off: nothing",
    sent: true, asked: OWN("91-the-rules", "rules UO1 to UO5 and section 10.2"), when: "when the browser has a blocker",
    words: ["ip", "filter lists", "filters", "update", "refresh"], back: "checks",
  },
  {
    id: "clear data", cat: "privacy", group: STRINGS.g_clear, kind: "action", control: "button",
    name: STRINGS.clear_name, says: STRINGS.clear_says, extra: [STRINGS.clear_sites, STRINGS.clear_history, STRINGS.clear_downloads],
    leaves: "Nothing is sent by the clearing. After cookies and site data are cleared, the open pages are loaded again, so their sites are contacted, as when a page is reloaded",
    asked: DIRECTION("59-settings", "section 5.9, “what to clear and when”"), when: "when at least one of its boxes can be carried out (EP8)",
    words: ["delete", "erase", "wipe", "cache", "browsing data", "forget"], back: "none",
  },
  ...KIND_ORDER.map((kind) => ({
    id: PERM_KEY[kind], cat: "privacy", group: STRINGS.g_perm, kind: "setting", control: "choice",
    name: PROMPTS[`row_${kind}`], says: fill(STRINGS.perm_says, { what: WHAT[kind] }),
    values: [["ask", STRINGS.perm_ask], ["block", STRINGS.perm_block]], def: "ask",
    leaves: "Nothing because of the setting. With “Sites ask first”, a site gets the thing only after you allow it",
    asked: PROMPT("16-settings-this-specification-needs", "section 16"), when: "when the question for that kind is offered (rule PQ3 of permission prompts)",
    words: { location: ["gps", "position", "geolocation", "where i am"], camera: ["webcam", "video"], microphone: ["mic", "audio", "sound"], notifications: ["push", "alerts"], clipboard: ["paste", "copy"] }[kind]
      .concat(["permission", "permissions", "allow"]),
    back: "usual",
  })),
  {
    id: "permissions.take_back_after_weeks", cat: "privacy", group: STRINGS.g_perm, kind: "setting", control: "choice",
    name: STRINGS.takeback_name, says: STRINGS.takeback_says,
    values: [4, 8, 26].map((n) => [String(n), fill(STRINGS.takeback_value, { n })]), def: String(TAKE_BACK_WEEKS),
    leaves: NOTHING, asked: PROMPT("61-the-rules", "rule PU9 and section 16"), words: ["expire", "revoke", "unused", "permission"], back: "usual",
  },
  {
    id: "the answers", cat: "privacy", group: STRINGS.g_perm, kind: "list", control: "list",
    name: STRINGS.answers_name, says: STRINGS.answers_says, def: "empty",
    leaves: "Nothing is sent: the list is on this computer. A site with a row “always allowed” gets the thing without a question",
    asked: PROMPT("41-the-rules", "rules PA8 and PA11, section 16 and follow-up 2"), words: ["permission", "permissions", "allowed", "blocked", "revoke"], back: "kept",
  },
  {
    id: "protected video", cat: "privacy", group: STRINGS.g_perm, kind: "setting", control: "switch",
    name: "(words of phase 4)", says: "", values: [["on", ""], ["off", ""]], def: "on",
    leaves: NOTHING, asked: PROMPT("10-protected-video-in-phase-4", "rule PV4"), hidden: "phase 4: a switch for every site, and “Reset” (rule PV4 of permission prompts)", back: "usual",
  },
  // Search
  {
    id: "search.engine", cat: "search", group: STRINGS.g_engine, kind: "setting", control: "choice",
    name: STRINGS.g_engine, says: STRINGS.engine_says,
    values: [["qwant", ENGINE]], def: "qwant", free: true, open: "an engine of the list of engines; today that list has one entry",
    leaves: "The text of a search, to the search engine, when you press Enter, with what any site learns from a visit: the internet address, and what the browser tells every site about itself",
    sent: true, asked: FIELD("53-the-engine-is-a-setting", "sections 5.3 and 5.4, and section 10"), words: ["default search", "provider", "web search"], back: "usual",
  },
  {
    id: "search.suggestions", cat: "search", group: STRINGS.g_engine, kind: "setting", control: "switch",
    name: ADDRESS_FIELD.sugg_label, says: ADDRESS_FIELD.sugg_says, borrowed: "address-field",
    extra: [ADDRESS_FIELD.sugg_what, ADDRESS_FIELD.sugg_sent, ADDRESS_FIELD.sugg_changed],
    // What "What is sent" folds away. The second paragraph says what is not sent, and is not searched (EF3).
    folded: [ADDRESS_FIELD.sugg_what, ADDRESS_FIELD.sugg_sent, ADDRESS_FIELD.sugg_not_sent],
    when: "when it is known that the engine's suggestion service may be called (follow-up 12 of the address field)",
    values: [["off", STRINGS.off], ["on", STRINGS.on]], def: "off",
    leaves: "Off: nothing. On: the text typed so far, to the search engine's suggestion service, each time it changes, with the internet address and the name and version of the browser",
    sent: true, asked: FIELD("6-the-switch-for-suggestions-from-the-search-engine", "section 6, and section 10"), words: ["autocomplete", "predictions", "keystrokes"], back: "usual",
  },
  // Appearance
  {
    id: "appearance.theme", cat: "appearance", group: "", kind: "setting", control: "choice",
    name: STRINGS.theme_name, says: STRINGS.theme_says,
    values: [["system", STRINGS.as_system], ["light", STRINGS.theme_light], ["dark", STRINGS.theme_dark]], def: "system",
    leaves: "Nothing is sent. A page can find out whether light or dark is in use",
    sites: true, asked: DIRECTION("59-settings", "section 5.9, “light, dark or the system's”"), words: ["theme", "dark mode", "night", "color", "colors", "scheme"], back: "usual",
  },
  {
    id: "appearance.text_size", cat: "appearance", group: "", kind: "setting", control: "choice",
    name: STRINGS.text_name, says: STRINGS.text_says,
    values: TEXT_SIZES.map((n) => [String(n), `${n}%`]), def: "100",
    leaves: NOTHING, asked: DIRECTION("59-settings", "section 5.9, “text size”"), words: ["font", "bigger", "larger", "scale"], back: "access",
  },
  {
    id: "appearance.bookmarks_bar", cat: "appearance", group: "", kind: "setting", control: "choice",
    name: STRINGS.bar_name, says: STRINGS.bar_says,
    values: [["new_tab", STRINGS.bar_newtab], ["always", STRINGS.bar_always]], def: "new_tab",
    leaves: NOTHING, asked: DIRECTION("52-layout", "section 5.2: “unless the person asks for it always”"), words: ["favourites", "favorites", "toolbar"], when: "when the browser has bookmarks", back: "usual",
  },
  // Keyboard
  {
    id: "keys.changed", cat: "keyboard", group: "", kind: "list", control: "keys",
    name: STRINGS.keys_name, says: STRINGS.keys_says, def: "empty: every command has its own keys",
    leaves: NOTHING, asked: DIRECTION("511-keyboard-and-accessibility", "section 5.11: “a settings page for changing keys”; section 5.9, “every command and its keys”"),
    words: ["shortcut", "shortcuts", "hotkey", "hotkeys", "keybinding", "key bindings"], back: "usual",
  },
  // Accessibility
  {
    id: "accessibility.motion", cat: "accessibility", group: "", kind: "setting", control: "choice",
    name: STRINGS.motion_name, says: STRINGS.motion_says,
    values: [["system", STRINGS.as_system], ["reduce", STRINGS.motion_reduce]], def: "system",
    leaves: "Nothing. Pages are not told: the engine answers every page that no wish is known",
    asked: DIRECTION("59-settings", "section 5.9, “motion”"), words: ["animation", "animations", "moving"], back: "access",
  },
  {
    id: "accessibility.strong_focus", cat: "accessibility", group: "", kind: "setting", control: "switch",
    name: STRINGS.focus_name, says: STRINGS.focus_says, values: [["off", STRINGS.off], ["on", STRINGS.on]], def: "off",
    leaves: NOTHING, asked: DIRECTION("59-settings", "section 5.9, “focus”"), words: ["ring", "highlight", "indicator"], back: "access",
  },
  {
    id: "accessibility.contrast", cat: "accessibility", group: "", kind: "setting", control: "choice",
    name: STRINGS.contrast_name, says: STRINGS.contrast_says,
    values: [["system", STRINGS.as_system], ["high", STRINGS.contrast_high]], def: "system",
    leaves: "Nothing. Pages are not told: the engine answers every page that no wish is known",
    asked: DIRECTION("59-settings", "section 5.9, “contrast”; section 5.11, the variant for high-contrast themes"), words: ["high-contrast", "colors"], back: "access",
  },
  {
    id: "accessibility.zoom", cat: "accessibility", group: "", kind: "setting", control: "choice",
    name: STRINGS.zoom_name, says: STRINGS.zoom_says, values: ZOOMS.map((n) => [String(n), `${n}%`]), def: "100",
    leaves: "Nothing is sent. A page can work out the zoom from the sizes it measures",
    sites: true, asked: DIRECTION("59-settings", "section 5.9, “zoom”"), words: ["magnify", "enlarge", "bigger", "larger", "size"], back: "access",
  },
  // About
  {
    id: "the version", cat: "about", group: STRINGS.g_version, kind: "line", control: "line",
    name: own("about_version"), says: "", borrowed: "own-requests",
    extra: [own("about_newest"), own("about_waiting"), own("about_last"), own("about_failed")],
    leaves: NOTHING, asked: OWN("101-about", "section 10.1 and rule UV4"), words: ["release", "build", "number"], back: "none",
  },
  {
    id: "check now", cat: "about", group: STRINGS.g_version, kind: "action", control: "button",
    name: own("check_now"), says: "", borrowed: "own-requests", check: true,
    leaves: "When pressed: the request for the index and, when there is a newer version, for it, and for newer lists while the lists' switch is on, to the makers' host, which sees the internet address and the time",
    sent: true, asked: OWN("71-the-rules", "rule UW6"), words: ["update", "upgrade", "ip"], when: "not in a copy that someone else updates (rule UO8 of own requests), and not where the file fixes updates to off (EA5)", back: "none",
  },
  {
    id: "updates.automatic", cat: "about", group: STRINGS.g_version, kind: "setting", control: "switch",
    name: own("updates_switch"), says: own("updates_note"), borrowed: "own-requests", extra: [own("updates_off"), own("packaged_note")],
    values: [["on", STRINGS.on], ["off", STRINGS.off]], def: CHECKS_TODAY["updates.automatic"], check: true,
    leaves: "On: about once a day, a request for the index and, when there is a newer version, for it, to the makers' host, which sees the internet address and the time; a download shows the kind of computer. Off: nothing, until “Check now” is pressed",
    sent: true, asked: OWN("91-the-rules", "rules UO1 to UO5 and section 10.1"), words: ["ip", "upgrade", "auto-update", "autoupdate", "security fixes"],
    when: "not in a copy that someone else updates (rule UO8 of own requests)", back: "checks",
  },
  {
    id: "what is new", cat: "about", group: STRINGS.g_version, kind: "page", control: "button",
    name: STRINGS.whatsnew_name, says: STRINGS.whatsnew_says,
    leaves: NOTHING, asked: DIRECTION("512-updates-and-attention", "section 5.12: “what changed is in About”"), words: ["changes", "changelog", "release notes", "news"], back: "none",
  },
  {
    id: "the terms", cat: "about", group: STRINGS.g_texts, kind: "page", control: "button",
    name: FIRST_RUN.s1_terms_heading, says: STRINGS.terms_says, extra: [STRINGS.versions_heading],
    leaves: NOTHING, asked: FIRST("52-the-rules", "rules FN7 and FN13"), words: ["legal", "conditions", "agreement", "eula"], back: "none",
  },
  {
    id: "the privacy notice", cat: "about", group: STRINGS.g_texts, kind: "page", control: "button",
    name: FIRST_RUN.s1_privacy_heading, says: STRINGS.privacy_says, extra: [STRINGS.versions_heading],
    leaves: NOTHING, asked: FIRST("52-the-rules", "rules FN7 and FN13"), words: ["legal", "policy", "data protection"], back: "none",
  },
  {
    id: "licences", cat: "about", group: STRINGS.g_licences, kind: "page", control: "button",
    name: STRINGS.licences_name, says: STRINGS.licences_says,
    leaves: NOTHING, asked: FIRST("52-the-rules", "rule FN7, and issue #179"), words: ["license", "licenses", "open source", "credits", "third party", "copyright"], back: "none",
  },
  {
    id: "report a problem", cat: "about", group: STRINGS.g_report, kind: "action", control: "button",
    name: STRINGS.report_name, says: STRINGS.report_says,
    leaves: "Nothing when the button is pressed. A report goes out only when you send it, as #77 specifies",
    sent: true, asked: DIRECTION("59-settings", "section 5.9, “how to report a problem”; the report itself is #77's"), words: ["bug", "feedback", "broken", "help", "support"], back: "none",
  },
];

export const item = (id) => {
  const found = ITEMS.find((entry) => entry.id === id);
  if (!found) throw new Error(`no such item: ${id}`);
  return found;
};
export const SETTINGS = ITEMS.filter((entry) => entry.kind === "setting");
export const shownItems = () => ITEMS.filter((entry) => !entry.hidden);

/** EE4: the usual value of a setting in a mode. */
export const usual = (entry, mode) => (typeof entry.def === "object" ? entry.def[mode] : entry.def);
export const wordsOfValue = (entry, value) => (entry.values.find(([stored]) => stored === value) ?? [value, value])[1];

/** EE3, EF11: whether anything can leave the computer because of the item. */
export const canLeave = (entry) => entry.leaves !== NOTHING && !/^Nothing(\.|:| because of the setting\. With)/.test(entry.leaves);

/** EE3: the browser itself sends something because of the item that it otherwise would not; the others change what a site gets or can find out. */
export const sentByBrowser = (entry) => Boolean(entry.sent) || ["startup.open", "blocking.enabled", "blocking.off_for_sites", "clear data"].includes(entry.id);

// ---------- A profile, for the worked examples ----------
//
// own      values that the person set, by name (only those that differ are kept: EN2)
// lists    the three lists (EN2); keys: commands whose keys were changed
// fixed    what the file beside the program fixes in this profile (EA3, EA9); file: what the file holds
// older    the profile was made by a version without the two checks (EU1)
// made     the defaults of the two checks in the release that made the profile; a release made today, if none is given
export function profile({ mode = "user-friendly", own: set = {}, lists = {}, keys = {}, fixed = {}, older = false, packaged = false, made = null } = {}) {
  // Rule UO2 of own requests: a default is read once, when the profile is made. An older profile was made without the checks.
  const madeWith = older ? { "updates.automatic": "off", "blocking.update_lists": "off" } : { ...(made ?? checkDefaults(mode)) };
  // EA9: the file's "off" is always in force; its "on" only for a check that is on by default in this profile.
  const inForceOfFile = Object.fromEntries(Object.entries(fixed).filter(([name, value]) => value === "off" || madeWith[name] === "on"));
  return {
    mode, own: { ...set }, keys: { ...keys }, fixed: inForceOfFile, file: { ...fixed }, older, packaged, madeWith,
    lists: { "site_data.keep_for_sites": [], "blocking.off_for_sites": [], "the answers": [], ...lists },
  };
}

/** EE4, EU2: the usual value of a check is the default its profile was made with; of any other setting, that of the mode. */
export const usualIn = (p, entry) => (entry.back === "checks" ? p.madeWith[entry.id] : usual(entry, p.mode));

/** EE4, EA3: the value in force. The file comes first, then the person's own value, then the usual one. */
export function inForce(p, id) {
  const entry = item(id);
  if (id in p.fixed) return p.fixed[id];
  if (id === "protection.mode") return p.mode;
  return p.own[id] ?? usualIn(p, entry);
}

/** EE9: the settings that carry the mark "Changed by you". */
export const changedByYou = (p) =>
  SETTINGS.filter((entry) => !entry.hidden && shownIn(p, entry) && !entry.noUsual && !(entry.id in p.fixed) && p.own[entry.id] !== undefined && p.own[entry.id] !== usualIn(p, entry)).map((entry) => entry.id);

// ---------- EF: search ----------

const fold = (words) =>
  words
    .toLowerCase()
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/['’]s\b/g, "")
    .replace(/['’]/g, "");
/** EF2: a text as its words. Anything that is not a letter or a digit divides. */
export const wordsOf = (words) => fold(words).split(/[^a-z0-9]+/).filter(Boolean);

/** EF3: everything of an item that is searched, with the engine's name in its place. */
export function searchedText(entry, p = profile()) {
  const parts = [CATEGORY_NAME[entry.cat], entry.group, entry.name, entry.says, ...(entry.extra ?? []), ...(entry.values ?? []).map(([, words]) => words), ...(entry.words ?? [])];
  if (entry.kind === "list" && entry.control === "list") parts.push(...p.lists[entry.id].map((row) => (typeof row === "string" ? row : `${row.host} ${row.what} ${row.state}`)));
  if (entry.control === "keys") for (const command of COMMANDS) parts.push(command.label, ...keysOf(p, command.name));
  if (entry.id in p.fixed) parts.push(STRINGS.fixed_line, "administrator", "managed", "locked", "policy");
  return fill(parts.join(" "), { engine: ENGINE });
}

/** EF7: words for which there is no setting, and the sentence that says why. */
export const NO_SETTING = [
  ["none_language", ["language", "languages", "translate", "translation", "locale", "english"], "Decision 7 of the UX direction: English only for the first release"],
  ["none_telemetry", ["telemetry", "analytics", "usage data", "data collection", "diagnostic"], "The roadmap's privacy commitments: \"No telemetry by default\"; and no specification describes any"],
  ["none_account", ["account", "sync", "synchronise", "synchronize", "sign in to the browser", "profile sync"], "Section 5.9 of the UX direction: there is no account category"],
  ["none_crash", ["crash", "crashes", "crash report"], "Section 5.12 of the UX direction, and issue #177: asked at the time of a crash, never in advance"],
  ["none_tabs", ["vertical", "sidebar", "side panel", "tab position", "tabs on the side"], "Decision 1 of the UX direction: tabs along the top, and only there"],
  ["none_extensions", ["extension", "extensions", "add-on", "addon", "addons", "plugin", "plugins"], "The roadmap: extensions come in phase 4"],
  ["none_passwords", ["password", "passwords", "autofill", "passkey"], "The roadmap: no built-in manager at first"],
  ["none_video", ["protected video", "drm", "widevine", "playready"], "Section 5.14 of the UX direction: its sentence, word for word"],
];

const startsOneOf = (typed, words) => typed.every((t) => words.some((w) => w.startsWith(t)));

/** EF8: the button under the list of categories is no setting; these words bring it. */
export const RESET_WORDS = wordsOf(`${STRINGS.reset_button} reset restore default defaults factory original undo`);

/** EE10, EF10: what this copy does not show: "Check now" where someone else updates the copy or the file fixes updates to off (EA5), and the switch for updates where someone else updates the copy. */
export const shownIn = (p, entry) => !(entry.id === "check now" && (p.packaged || p.fixed["updates.automatic"] === "off")) && !(entry.id === "updates.automatic" && p.packaged);

/** EF3: the items that a text finds, in the order of the page (EF5), and the sentences of EF7. */
export function search(text, p = profile()) {
  const typed = wordsOf(text);
  if (typed.length === 0) return { typed, found: [], none: [], button: false, line: null };
  const found = shownItems().filter((entry) => startsOneOf(typed, wordsOf(searchedText(entry, p))));
  for (let i = found.length - 1; i >= 0; i -= 1) if (!shownIn(p, found[i])) found.splice(i, 1); // EF10
  const none = NO_SETTING.filter(([, phrases]) => phrases.some((phrase) => startsOneOf(typed, wordsOf(phrase)))).map(([name]) => name);
  const line =
    found.length === 0 ? fill(STRINGS.search_none, { text }) : fill(found.length === 1 ? STRINGS.search_one : STRINGS.search_many, { n: found.length, text });
  return { typed, found, none, button: startsOneOf(typed, RESET_WORDS), line };
}

// ---------- EK: commands and their keys ----------

// The commands of the window as it is today (preck/shell/src/commands.rs), with two more
// that the examples need. The whole list is #73's.
export const COMMANDS = [
  { name: "navigation.back", label: "Back", keys: ["Alt+Left"] },
  { name: "navigation.forward", label: "Forward", keys: ["Alt+Right"] },
  { name: "navigation.reload", label: "Reload", keys: ["F5", "Ctrl+R"] },
  { name: "address.focus", label: "Go to the address", keys: ["Ctrl+L", "Alt+D"] },
  { name: "focus.switch", label: "Switch between the interface and the page", keys: ["F6"] },
  { name: "focus.next", label: "Go to the next control", keys: ["Tab"], fixed: true },
  { name: "focus.previous", label: "Go to the previous control", keys: ["Shift+Tab"], fixed: true },
  { name: "focus.press", label: "Press the button that has the keyboard", keys: ["Space"], fixed: true },
  { name: "address.cancel", label: "Put back the address", keys: ["Escape"], fixed: true },
  { name: "settings.open", label: "Settings", keys: [] },
  { name: "tab.new", label: "New tab", keys: ["Ctrl+T"] },
];
export const SYSTEM_KEYS = ["Alt+F4", "Alt+Tab", "Ctrl+Alt+Delete", "Alt+Space"]; // EK5: examples; the list is #73's
export const keysOf = (p, name) => p.keys[name] ?? COMMANDS.find((c) => c.name === name).keys;

/** EK3: a key needs Ctrl or Alt with it, or is a function key. */
export const usableKey = (keys) => /^(Ctrl\+|Alt\+)/.test(keys) || /^(Shift\+)?F([1-9]|1[0-2])$/.test(keys);

/** EK2 to EK6: giving a command a key. `take` is the answer "Use it here instead". */
export function giveKey(p, name, keys, { take = false } = {}) {
  const command = COMMANDS.find((c) => c.name === name);
  if (command.fixed) return { ok: false, line: STRINGS.key_fixed, profile: p };
  if (SYSTEM_KEYS.includes(keys)) return { ok: false, line: fill(STRINGS.key_system, { keys }), profile: p };
  if (!usableKey(keys)) return { ok: false, line: fill(STRINGS.key_bad, { keys }), profile: p };
  const holder = COMMANDS.find((c) => c.name !== name && keysOf(p, c.name).includes(keys));
  if (holder?.fixed) return { ok: false, line: STRINGS.key_fixed, profile: p };
  if (holder && !take) return { ok: false, asks: true, line: fill(STRINGS.key_taken, { keys, command: holder.label }), profile: p };
  const next = { ...p, keys: { ...p.keys } };
  if (holder) next.keys[holder.name] = keysOf(p, holder.name).filter((k) => k !== keys);
  next.keys[name] = [...keysOf(p, name).filter((k) => k !== keys), keys];
  return { ok: true, line: null, profile: tidyKeys(next) };
}
export function removeKey(p, name, keys) {
  const command = COMMANDS.find((c) => c.name === name);
  if (command.fixed) return { ok: false, line: STRINGS.key_fixed, profile: p };
  const next = { ...p, keys: { ...p.keys, [name]: keysOf(p, name).filter((k) => k !== keys) } };
  return { ok: true, line: null, profile: tidyKeys(next) };
}
/** EN2: only what differs is kept. */
function tidyKeys(p) {
  for (const command of COMMANDS) {
    const now = p.keys[command.name];
    if (now && now.length === command.keys.length && now.every((k) => command.keys.includes(k))) delete p.keys[command.name];
  }
  return p;
}
export const changedCommands = (p) => Object.keys(p.keys);
export function sharedKeys(p) {
  const seen = new Map();
  const shared = [];
  for (const command of COMMANDS) for (const keys of keysOf(p, command.name)) seen.has(keys) ? shared.push(keys) : seen.set(keys, command.name);
  return shared;
}

// ---------- EP1 to EP4: the mode, and the settings under it ----------

export const MODE_KEYS = MODE_SETTINGS.map((s) => s.key);
const ownOfMode = (p) => Object.fromEntries(MODE_KEYS.filter((key) => p.own[key] !== undefined).map((key) => [key, p.own[key]]));

/** EP2: switching the mode in Settings. It is the first-run screen's rule, asked of its model. */
export function chooseMode(p, to) {
  if (to === p.mode) return { asks: false, heading: null, lines: [], after: p };
  const result = switchMode({ mode: p.mode, own: ownOfMode(p) }, to);
  const lines = [];
  if (to === "privacy-first") lines.push(STRINGS.q_close_body);
  if (result.putBack.length > 0) lines.push(fill(STRINGS.q_put_back, { settings: result.putBack.map((key) => item(key).name).join("; ") }));
  const after = { ...p, mode: to, own: Object.fromEntries(Object.entries(p.own).filter(([key]) => !MODE_KEYS.includes(key))) };
  return {
    asks: result.asks,
    heading: result.asks ? (to === "privacy-first" ? STRINGS.q_pf_heading : STRINGS.q_uf_heading) : null,
    yes: to === "privacy-first" ? STRINGS.q_pf_yes : STRINGS.q_uf_yes,
    lines,
    said: [to === "privacy-first" ? STRINGS.mode_pf_on : STRINGS.mode_uf_on, STRINGS.mode_pages],
    after,
  };
}

/** EE5, EP4: changing one setting. A change that leads to deleting asks first. */
export function change(p, id, value) {
  const entry = item(id);
  if (id in p.fixed) return { ok: false, asks: false, line: STRINGS.fixed_line, after: p };
  if (id === "protection.mode") return chooseMode(p, value);
  if (!entry.free && !entry.values.some(([stored]) => stored === value)) throw new Error(`${id} has no value ${value}`);
  const after = { ...p, own: { ...p.own, [id]: value } };
  if (value === usualIn(p, entry)) delete after.own[id]; // EN2
  const said = [];
  if (id === "search.engine" && value !== inForce(p, id)) {
    if (inForce(p, "search.suggestions") === "on") said.push(ADDRESS_FIELD.sugg_changed);
    delete after.own["search.suggestions"]; // the address field, section 6.2
  }
  const asks = id === "site_data.clear_on_close" && value === "on" && inForce(p, id) !== "on";
  return { ok: true, asks, heading: asks ? STRINGS.q_close_heading : null, yes: STRINGS.q_close_yes, lines: asks ? [STRINGS.q_close_body] : [], said, after };
}

// ---------- ER: putting everything back ----------

const ACCESS = (entry) => entry.back === "access";

/** ER3 to ER6: what "Put all settings back" would do. `box` is the box of ER6. */
export function plan(p, { box = false } = {}) {
  const rows = [];
  const warnings = [];
  const under = {};
  let boxShown = false;
  const stays = (id) => item(id).back === "checks" && usualIn(p, item(id)) === "off"; // EU6: a check that is off by default is left as its person set it
  const kept = changedByYou(p).filter(stays); // these stay, and still carry the mark
  const after = { ...p, own: { ...p.own }, keys: {} };
  for (const id of changedByYou(p)) {
    const entry = item(id);
    if (stays(id)) continue; // EU6
    if (ACCESS(entry)) {
      boxShown = true;
      if (!box) continue;
    }
    const to = usualIn(p, entry);
    rows.push(fill(STRINGS.reset_row, { name: fill(entry.name, { engine: wordsOfValue(item("search.engine"), inForce(p, "search.engine")) }), from: wordsOfValue(entry, p.own[id]), to: wordsOfValue(entry, to) }));
    if (id === "site_data.clear_on_close" && to === "on") warnings.push(STRINGS.reset_warn_close);
    if (id === "updates.automatic" && to === "on") warnings.push(STRINGS.reset_warn_updates);
    if (id === "blocking.update_lists" && to === "on") warnings.push(STRINGS.reset_warn_lists);
    if (id === "search.engine") warnings.push(fill(STRINGS.reset_warn_engine, { engine: wordsOfValue(entry, to) }));
    if (id === "startup.open" && to === "last_tabs") warnings.push(STRINGS.reset_warn_tabs);
    if (warnings.length > 0 && !Object.values(under).includes(warnings.at(-1))) under[rows.at(-1)] = warnings.at(-1);
    delete after.own[id];
  }
  const keys = changedCommands(p).length;
  if (keys > 0) rows.push(fill(STRINGS.reset_keys, { n: keys }));
  const notes = [fill(STRINGS.reset_untouched, { mode: MODE_NAME[p.mode] })];
  if (Object.keys(p.fixed).length > 0) notes.push(STRINGS.reset_fixed);
  // EU6: the sentence counts a check that is off by default, shown in this copy, and not fixed by the file (of that one EA7 speaks).
  const offByDefault = FIXABLE.filter((id) => p.madeWith[id] === "off" && shownIn(p, item(id)) && !(id in p.fixed));
  if (offByDefault.length > 0) notes.push(offByDefault.length === 2 ? STRINGS.reset_checks : offByDefault[0] === "updates.automatic" ? STRINGS.reset_check_updates : STRINGS.reset_check_lists);
  const asks = rows.length > 0 || boxShown || kept.length > 0; // ER7: no question only when no setting carries the mark
  return { asks, rows, warnings, under, boxShown, notes, after: rows.length > 0 ? after : p, line: asks ? null : STRINGS.reset_nothing };
}

// ---------- EA: the file beside the program ----------

export const FIXABLE = ["updates.automatic", "blocking.update_lists"]; // EA1: these two, and no others

/** EA1, EA2: reading the file. An entry that is not one of the two names, or not on or off, is not used. */
export function readFile(content, { packaged = false } = {}) {
  const fixed = {};
  const unread = [];
  if (content === null) return { fixed, unread };
  let entries;
  try {
    entries = JSON.parse(content);
  } catch {
    return { fixed, unread: ["the whole file"] };
  }
  if (entries === null || typeof entries !== "object" || Array.isArray(entries)) return { fixed, unread: ["the whole file"] };
  for (const [name, value] of Object.entries(entries)) {
    if (FIXABLE.includes(name) && (value === "on" || value === "off") && !(packaged && name === "updates.automatic")) fixed[name] = value;
    else unread.push(name);
  }
  return { fixed, unread };
}

/** EA4, EA5, and rule UO8 of own requests: what About and the switch for the lists show. */
export function checksView(p) {
  const updates = p.packaged ? "packaged" : inForce(p, "updates.automatic");
  const lists = inForce(p, "blocking.update_lists");
  const managed = !p.packaged && p.fixed["updates.automatic"] === "off";
  const about = [];
  if (p.packaged) about.push(`“${own("packaged_note")}”`);
  else {
    about.push(`the switch, ${updates}${"updates.automatic" in p.fixed ? ", fixed" : ""}`);
    if (!managed) about.push(`“${own("check_now")}”`);
    else about.push(`the line “${STRINGS.fixed_no_check}” in the place of the line for “off”`);
  }
  const checkNow = !p.packaged && !managed;
  const settings = { "updates.automatic": p.packaged ? "off" : updates, "blocking.update_lists": lists };
  const held = { lists: "older" };
  const one = (asked) => requestsOfOneCheck({ mode: p.mode, settings, running: "1.4.1", held, platform: PLATFORMS[0], packaged: p.packaged || managed, asked }, EXAMPLE_INDEX);
  return {
    about: about.join(" and "),
    lists: `the switch, ${lists}${"blocking.update_lists" in p.fixed ? ", fixed" : ""}`,
    checkNow,
    byItself: one(false),
    whenAsked: checkNow ? one(true) : null,
  };
}

// ---------- EU: a profile that is older than the two checks ----------

/** EU3 to EU5: what the first start of a version with the checks shows, and what it leaves. */
export function startWithChecks(p, { asked = false, startedWithAddress = false } = {}) {
  if (!p.older) return { view: "none", why: "A new profile: each check is as the release has it, and the welcome page asks about one that is off (rules UO2 and UO7 of own requests)", asked };
  if (FIXABLE.every((id) => p.fixed[id] === "off")) return { view: "none", why: "The file fixes both switches to off: there is nothing to turn on (EU7)", asked: true };
  if (asked) return { view: "none", why: "The view was shown once, and is not shown again (EU5)", asked: true };
  return {
    view: startedWithAddress ? "the view, in a tab behind the page that was asked for" : "the view, in a tab in front",
    why: "The first start of a version with the checks, in a profile that is older than they are (EU3)",
    asked: true,
  };
}

// ---------- EO: the page, as a machine that takes one key at a time ----------

/** EO2: the places where Tab stops, in order, for what the page shows. */
export function stops(state) {
  // EO6: a question holds the keyboard until it is answered. Its box, if it has one, stands above its two answers.
  if (state.question) return [...(state.question.box ? ["box"] : []), "question: Cancel", `question: ${state.question.yes}`];
  const out = ["search field", "filter button", "categories", "put all back"];
  if (state.undo) out.push("Undo");
  const shown = state.text ? search(state.text, state.p).found : shownItems().filter((entry) => entry.cat === state.cat && shownIn(state.p, entry));
  for (const entry of shown) out.push(entry.id);
  return out;
}

export function open({ p = profile(), at = null } = {}) {
  const place = { "Change mode": ["privacy", "protection.mode"], "Settings for all sites": ["privacy", "protection.mode"], "Open settings": ["privacy", "blocking.enabled"] }[at];
  return { p, cat: place ? place[0] : "general", focus: place ? place[1] : "search field", on: place && place[1] === "protection.mode" ? p.mode : null, text: "", question: null, undo: null, said: [] };
}

const choiceOf = (state) => {
  if (state.question) return null;
  const entry = ITEMS.find((candidate) => candidate.id === state.focus);
  return entry && entry.control === "choice" ? entry : null;
};

/** EO3 to EO8: one key. */
export function press(state, key) {
  const s = { ...state, said: [] };
  const order = stops(s);
  const entry = choiceOf(s);
  if (key.startsWith("type:")) {
    if (s.focus !== "search field") throw new Error("typing outside the search field");
    s.text = key.slice(5);
    const result = search(s.text, s.p);
    s.said = [result.line, ...result.none.map((name) => STRINGS[name])];
    return s;
  }
  if (key === "Tab" || key === "Shift+Tab") {
    const index = order.indexOf(s.focus);
    s.focus = order[(index + (key === "Tab" ? 1 : order.length - 1)) % order.length];
    const next = choiceOf(s);
    s.on = next ? inForce(s.p, next.id) : null; // EO4: focus lands on the value in force
    return s;
  }
  if (key === "Down" || key === "Up") {
    if (s.focus === "categories" && !s.text) {
      const index = CATEGORIES.findIndex(([id]) => id === s.cat);
      s.cat = CATEGORIES[(index + (key === "Down" ? 1 : CATEGORIES.length - 1)) % CATEGORIES.length][0]; // EO3: looking changes nothing
    } else if (entry) {
      const index = entry.values.findIndex(([stored]) => stored === s.on);
      s.on = entry.values[(index + (key === "Down" ? 1 : entry.values.length - 1)) % entry.values.length][0]; // EO4: an arrow moves, and does not choose
    }
    return s;
  }
  if (key === "Escape") {
    if (s.question) {
      s.focus = s.question.from; // EO6: back to where the question was asked
      s.on = s.question.on;
      s.question = null;
    } else if (s.text) {
      s.text = ""; // EF9
      s.focus = "search field";
      s.on = null;
    }
    return s;
  }
  if (key === "Space" || key === "Enter") {
    if (s.question) {
      if (s.focus === "box") {
        s.question = { ...s.question, ticked: !s.question.ticked };
        return s;
      }
      const yes = s.focus !== "question: Cancel";
      const asked = s.question;
      s.question = null;
      s.focus = asked.from;
      s.on = asked.on;
      if (yes) {
        if (asked.reset) {
          const done = plan(s.p, { box: asked.ticked });
          if (done.rows.length === 0) s.said = [STRINGS.reset_none_done]; // the question listed nothing, and the box was left as it was
          else {
            s.undo = s.p; // ER8
            s.p = done.after;
            s.said = [STRINGS.reset_done];
          }
        } else {
          s.undo = null; // ER8
          s.p = asked.after;
          s.said = asked.said ?? [];
          if (s.on !== null) s.on = inForce(s.p, s.focus);
        }
      }
      return s;
    }
    if (s.focus === "put all back") {
      const todo = plan(s.p);
      if (!todo.asks) s.said = [todo.line];
      else {
        s.question = { reset: true, box: todo.boxShown, ticked: false, yes: STRINGS.reset_yes, from: "put all back", on: null };
        s.focus = "question: Cancel"; // EO6
      }
      return s;
    }
    if (s.focus === "Undo") {
      s.p = s.undo;
      s.undo = null;
      s.focus = "put all back";
      s.said = [STRINGS.reset_undone];
      return s;
    }
    const target = ITEMS.find((candidate) => candidate.id === s.focus);
    if (target && target.kind === "setting") {
      const value = target.control === "switch" ? target.values.find(([stored]) => stored !== inForce(s.p, target.id))[0] : s.on;
      const result = change(s.p, target.id, value);
      if (result.ok === false) s.said = [result.line];
      else if (result.asks) {
        s.question = { after: result.after, yes: result.yes, said: result.said, from: s.focus, on: inForce(s.p, target.id) };
        s.focus = "question: Cancel";
      } else {
        if (JSON.stringify(result.after) !== JSON.stringify(s.p)) s.undo = null; // ER8: "Undo" stays until another setting is changed
        s.p = result.after;
        s.said = result.said ?? [];
      }
    }
    return s;
  }
  throw new Error(`no such key: ${key}`);
}

export const run = (state, keys) => keys.reduce((s, key) => press(s, key), state);

// ---------- Drawing (EX1: every drawing is made from the strings) ----------

export function wrap(words, width, indent = "") {
  const out = [];
  let line = indent;
  for (const word of words.split(" ")) {
    if (line.trim().length > 0 && (line + " " + word).length > width) {
      out.push(line);
      line = indent + word;
    } else line = line.trim().length > 0 ? `${line} ${word}` : indent + word;
  }
  if (line.trim().length > 0) out.push(line);
  return out;
}

const WIDTH = 74;
const beside = (left, right) => (left.length + right.length + 2 > WIDTH ? [left, " ".repeat(WIDTH - right.length) + right] : [left + " ".repeat(WIDTH - left.length - right.length) + right]);

/** One item as it stands on the page, for a profile and a few made-up facts. */
export function drawItem(entry, p, facts = {}) {
  const name = fill(entry.name, { engine: ENGINE, ...facts });
  const out = [];
  const value = entry.kind === "setting" ? inForce(p, entry.id) : null;
  const mark = changedByYou(p).includes(entry.id) ? [`      ${STRINGS.changed_mark}   [ ${STRINGS.put_back} ]`] : [];
  if (entry.id === "protection.mode") {
    for (const mode of MODES) {
      out.push(`  (${p.mode === mode ? "o" : " "}) ${MODE_NAME[mode]}`);
      const sentences = mode === "user-friendly" ? [FIRST_RUN.uf_1, FIRST_RUN.uf_2, FIRST_RUN.uf_3] : [FIRST_RUN.pf_1, FIRST_RUN.pf_2, FIRST_RUN.pf_3];
      out.push(...wrap(sentences.join(" "), WIDTH, "      "));
      if (mode === "privacy-first") out.push(...wrap(FIRST_RUN.pf_warning, WIDTH, "      "));
    }
    return out;
  }
  if (entry.control === "switch") out.push(...beside(`  ${name}`, `[ ${wordsOfValue(entry, value)} ]`));
  else if (entry.control === "choice") out.push(...beside(`  ${name}`, `[ ${wordsOfValue(entry, value)} v ]`));
  else if (entry.control === "folder") out.push(...beside(`  ${name}  ${facts.folder ?? ""}`, `[ ${STRINGS.downloads_change} ]`));
  else if (entry.control === "button") out.push(`  [ ${name} ]`);
  else out.push(`  ${name}`);
  if (entry.says) out.push(...wrap(fill(entry.says, { engine: ENGINE }), WIDTH, "      "));
  for (const line of entry.always ?? []) out.push(...wrap(line, WIDTH, "      ")); // EG2: a second line that is always there
  out.push(...mark);
  if (entry.id in p.fixed) out.push(...wrap(STRINGS.fixed_line, WIDTH, "      "));
  for (const line of facts.lines?.[entry.id] ?? []) out.push(...wrap(line, WIDTH, "      "));
  // The line for "off" of own requests stands under a check while it is off; where the file fixes updates to off, EA4 has another in its place.
  if (entry.back === "checks" && value === "off") {
    const managed = entry.id === "updates.automatic" && p.fixed[entry.id] === "off";
    out.push(...wrap(managed ? STRINGS.fixed_no_check : fill(own(entry.id === "updates.automatic" ? "updates_off" : "lists_off"), facts), WIDTH, "      "));
  }
  if (entry.control === "list") {
    const rows = p.lists[entry.id];
    if (entry.id === "site_data.keep_for_sites" && inForce(p, "site_data.clear_on_close") !== "on") out.push(...wrap(STRINGS.keep_unused, WIDTH, "      ")); // EP5
    if (rows.length === 0) out.push(`      ${{ "site_data.keep_for_sites": STRINGS.keep_empty, "blocking.off_for_sites": STRINGS.offsites_empty, "the answers": STRINGS.answers_empty }[entry.id]}`);
    for (const row of rows) out.push(...beside(`      ${typeof row === "string" ? row : `${row.host}   ${row.what}   ${row.state}`}`, `[ ${PROMPTS.btn_remove} ]`));
    const buttons = [];
    if (entry.id === "site_data.keep_for_sites") buttons.push(`[ ${STRINGS.add_site} ]`);
    if (rows.length > 0) buttons.push(`[ ${STRINGS.remove_all} ]`);
    if (buttons.length > 0) out.push(`      ${buttons.join("  ")}`);
  }
  return out;
}

/** A category, or the results of a search, as a drawing. */
export function drawView(p, { cat = null, text = "", only = null, facts = {} } = {}) {
  const result = text ? search(text, p) : null;
  const shown = (result ? result.found : shownItems().filter((entry) => entry.cat === cat)).filter((entry) => (!only || only.includes(entry.id)) && shownIn(p, entry));
  const out = [];
  if (result) out.push(result.line, "");
  let lastCat = result ? null : cat;
  let lastGroup = null;
  if (!result) out.push(CATEGORY_NAME[cat], "");
  for (const entry of shown) {
    if (entry.cat !== lastCat) {
      if (out.length > 2) out.push("");
      out.push(CATEGORY_NAME[entry.cat]);
      lastCat = entry.cat;
      lastGroup = null;
    }
    if (entry.group && entry.group !== lastGroup && entry.group !== entry.name) {
      out.push(` ${entry.group}`);
    }
    lastGroup = entry.group;
    out.push(...drawItem(entry, p, facts));
    // EF5: a setting that is found only by a line that is folded away is shown with that line open.
    const plain = [CATEGORY_NAME[entry.cat], entry.group, entry.name, entry.says, ...(entry.values ?? []).map(([, words]) => words), ...(entry.words ?? [])].join(" ");
    if (result && entry.folded && !startsOneOf(result.typed, wordsOf(fill(plain, { engine: ENGINE })))) {
      out.push(`      ${entry.folded[0]}`);
      for (const line of entry.folded.slice(1)) out.push(...wrap(fill(line, { engine: ENGINE }), WIDTH, "        "));
    }
  }
  if (result) for (const name of result.none) out.push("", ...wrap(STRINGS[name], WIDTH, "  "));
  return out;
}

export const box = (lines, width = WIDTH + 2) => {
  const edge = `+${"-".repeat(width)}+`;
  return [edge, ...lines.map((line) => `| ${line.padEnd(width - 1)}|`), edge];
};

/** The question of ER4, as a drawing. */
export function drawPlan(p, options = {}) {
  const todo = plan(p, options);
  const out = [STRINGS.reset_q_heading, todo.rows.length > 0 ? STRINGS.reset_q_changes : STRINGS.reset_q_none];
  for (const row of todo.rows) {
    out.push(...wrap(row, WIDTH - 2, "  "));
    if (todo.under[row]) out.push(...wrap(todo.under[row], WIDTH - 6, "      "));
  }
  if (todo.boxShown) out.push(...wrap(`[${options.box ? "x" : " "}] ${STRINGS.reset_box}`, WIDTH, ""));
  for (const note of todo.notes) out.push(...wrap(note, WIDTH, ""));
  const buttons = `[ ${STRINGS.cancel} ]   [ ${STRINGS.reset_yes} ]`;
  out.push(" ".repeat(WIDTH - buttons.length) + buttons);
  return out;
}
