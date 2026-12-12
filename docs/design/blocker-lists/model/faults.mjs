// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Breaks the model on purpose, one fault at a time, and expects examples.mjs to fail each time.
// A check that cannot fail checks nothing. Run it with: node faults.mjs
//
// Changed after the legal review (issue #252): the faults from "BL5: a list ships although the
// things the answers ask for are not built" on are new, and a broken copy that passes every check and
// prints something else than expected.txt now counts as noticed, and is counted apart.
//
// The faults after the line "From the second reading" are a second reader's: each of them passed
// every check, and printed what expected.txt holds, until the checks were made to try every row,
// every entry and every list in turn. Their names begin with the reader's own number.
//
// The broken copies are written into this folder, because the model reads its
// neighbours by their place (the site button's model, own-requests.md), and are
// removed again whatever happens.

import { spawnSync } from "node:child_process";
import { readFileSync, unlinkSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const model = readFileSync(join(here, "model.mjs"), "utf8");
const examples = readFileSync(join(here, "examples.mjs"), "utf8").replace('from "./model.mjs"', 'from "./fault-model.mjs"');
const expected = readFileSync(join(here, "expected.txt"), "utf8");

// Each fault: the rule it breaks, the text of model.mjs that is replaced, and what replaces it.
const FAULTS = [
  ["BL3: a list with no licence stated goes into the file", 'if (candidate.passOn !== "yes") {', 'if (candidate.passOn === "non-commercial") {'],
  ["BL3: a list that forbids commercial use goes into the file", 'if (candidate.passOn !== "yes") {', 'if (candidate.passOn === "not-stated") {'],
  ["BL4: a list that was not taken goes into the file", '  if (!candidate.wanted) return { in: false, why: "may be passed on; not taken (BL4)" };\n', ""],
  ["BL5: a list ships with its questions open", "  if (open.length > 0) {", "  if (open.length > 5) {"],
  ["BL5: a list that BL3 leaves out ships once questions are answered", "  if (!inFirstFile(candidate).in) return { may: false, why: inFirstFile(candidate).why };\n", ""],
  ["BL5: a list whose questions were not worked out ships", '  if (candidate.questions === null) return { may: false, why: "no: its questions were not worked out (BL5)" };\n', "  if (candidate.questions === null) return { may: true, why: \"yes\" };\n"],
  ["BL6: Privacy first reads one list more", "  return FIRST_FILE;\n}", '  return mode === "Privacy first" ? [...FIRST_FILE, "peter-lowe"] : FIRST_FILE;\n}'],
  ["BL7: the makers' own list may stop a real host", "    if (stops && !/^\\|\\|[a-z0-9.-]+\\.invalid\\^$/.test(line)) problems.push(`it stops a request to a real host: ${line}`);\n", ""],
  ["BL7: a rule of the makers' own list needs no issue", '    if (!stops && !/^! #[0-9]+/.test(lines[i - 1] ?? "")) problems.push(`no issue is named for: ${line}`);\n', ""],
  ["BL7: the makers' own list may withdraw a rule that lets go", '    if (withdraws && line.startsWith("@@")) problems.push(`it withdraws a rule that lets a request go: ${line}`);\n', ""],
  ["BK2: a rule that cannot be read is used", "    if (!readable) skipped.notRead += 1;", "    if (!readable) rules.push(rule);"],
  ["BK3: a rule that changes an address is used as a stop", 'name === "replace") used = false;', 'name === "replace") used = true;'],
  ["BK3: a rule that stops and names a copy does not stop", 'else if (name === "redirect") rule.standIn = value;', 'else if (name === "redirect") used = false;'],
  ["BK3: a rule that only names a copy stops", 'else if (name === "redirect") rule.standIn = value;', 'else if (name === "redirect" || name === "redirect-rule") rule.standIn = value;'],
  ["BK3: a rule that hides part of a page is read as a rule", "      skipped.notUsed += 1; // BK3: hiding, scripts, changes to a page's text\n      continue;", "      skipped.notRead += 1;\n      continue;"],
  ["BK4: a rule under a condition that does not hold is used", "    if (open.some((holds) => holds !== true)) {", "    if (open.length < 0) {"],
  ["BK4: a rule under a condition that cannot be read is used", "    if (open.some((holds) => holds !== true)) {", "    if (open.some((holds) => holds === false)) {"],
  ["BK4: a condition that cannot be read holds", "  if (!/^!?[a-z_0-9]+$/.test(text)) return null;", "  if (!/^!?[a-z_0-9]+$/.test(text)) return true;"],
  ["BK4: the other side of a condition that cannot be read is used", "      if (open.length > 0 && open[open.length - 1] !== null) open[open.length - 1] = !open[open.length - 1];", "      if (open.length > 0) open[open.length - 1] = !open[open.length - 1];"],
  ["BK4: `!#else` is taken for a comment", "      if (open.length > 0 && open[open.length - 1] !== null) open[open.length - 1] = !open[open.length - 1];\n", ""],
  ["BK5: a line that asks for another file is not told apart", "      skipped.includes += 1; // BK5: a list gives the browser nothing to fetch", "      skipped.comments += 1;"],
  ["A rule that lets go is not heeded", '      if (rules.some((rule) => rule.allow && matches(rule, question))) return "let go";\n', ""],
  ["A rule beyond exceptions is not", '      if (stops.some((rule) => rule.important)) return "stop";\n', ""],
  ["A rule for other sites only also stops the site's own request", "    if (rule.thirdParty && siteOf(url.hostname) === siteOf(new URL(question.page).hostname)) return false;\n", ""],
  ["A rule for scripts also stops images", "    if (rule.types.length > 0 && !rule.types.includes(question.for)) return false;\n", ""],
  ["A rule for the pages of one site stops on every site", "    if (rule.pages.length > 0 && !rule.pages.some(of)) return false;\n", ""],
  ["A withdrawn rule still stops", "  const rules = all.filter((rule) => !rule.bad && !withdrawn.has(rule.text));", "  const rules = all.filter((rule) => !rule.bad);"],
  ["BF3: the file holds a list with its hiding rules cut out", 'const bodies = lists.map((list) => Buffer.from(list.text, "utf8"));', 'const bodies = lists.map((list) => Buffer.from(list.text.replace(/^##.*\\n/m, ""), "utf8"));'],
  ["BC1: the length is not compared", '  if (bytes.length !== named.length) return no("BC1", "its length is not the one the index names (BC1, UV5)");\n', ""],
  ["BC1: a file of any size is read", '  if (bytes.length > limits.file) return no("BC1", "it is larger than a lists file may be (BC1)");\n', ""],
  ["BC1: a file that the index names as too large is fetched", '  if (named.length > limits.file) return { fetch: false, why: "the index names it as larger than a lists file may be (BC1)" };\n', ""],
  ["BC2: the SHA-256 is not compared", '  if (sha256(bytes) !== named.sha256) return no("BC2", "its SHA-256 is not the one the index names (BC2, UV5)");\n', ""],
  ["BC3: unpacking has no limit", "gunzipSync(bytes, { maxOutputLength: limits.unpacked })", "gunzipSync(bytes)"],
  ["BC4: a form with another number is read", '  if (first !== FIRST_LINE) return no("BC4", "it is in a form that this version does not know (BC4)");\n', ""],
  ["BC5: any number of lists is read", "  if (contents.lists.length < 1 || contents.lists.length > limits.lists || contents.examples.length > limits.examples) {", "  if (contents.lists.length < 1) {"],
  ["BC5: an example that cannot be tried is let through", "!isWebAddress(example.address) || !isWebAddress(example.page) ||", "!isWebAddress(example.address) ||"],
  ["BC5: the date is not compared with the index", '  if (contents.date !== named.date) return no("BC5", "its date is not the one the index names (BC5)");\n', ""],
  ["BC5: a list's SHA-256 is not compared", "    if (sha256(body) !== list.sha256) return no(", "    if (false) return no("],
  ["BC5: lengths that stop short of the end are accepted", "  if (at !== unpacked.length) return lengths;\n", ""],
  ["BC6: a list without a licence is used", "    if (SHOWN_FIELDS.some(", "    if ([].some("],
  ["BC6: a list that is not text is used", 'texts.push(new TextDecoder("utf-8", { fatal: true })', 'texts.push(new TextDecoder("utf-8", { fatal: false })'],
  ["BC7: older lists replace newer ones", '  if (inUse && contents.date < inUse) return no("BC7", "it is older than the lists in use (BC7, UV3)");\n', ""],
  ["BC7: a file that the index names as older is fetched", '  if (named.date < held.date) return { fetch: false, why: "the index names it as older than the lists in use (BC7)" };\n', ""],
  ["BC8: the examples are not tried", "    if (answer !== example.answer) {", "    if (answer === null) {"],
  ["BC8: a file with no examples is used", '  if (!answers.has("stop") || !answers.has("let go")) return no("BC8", "it has no example of each answer (BC8)");\n', ""],
  ["BC8: a file with no rule is said to have a wrong example", '  if (blocker.rules === 0) return no("BC8", "no rule in it could be read (BC8)");\n', ""],
  ["BC9: the older of two good files is read", "good.sort((a, b) => (a.date < b.date ? 1 : a.date > b.date ? -1 : 0));", "good.sort((a, b) => (a.date < b.date ? -1 : a.date > b.date ? 1 : 0));"],
  ["BC9: a file in the profile that fails is read", "  if (profile && profile.passes) good.push(", "  if (profile) good.push("],
  ["BC9: a file inside the browser that fails is read", "  if (builtIn && builtIn.passes) good.push(", "  if (builtIn) good.push("],
  ["BC10: a file that could not be used is fetched again", '  if (unusable.has(named.sha256)) return { fetch: false, why: "it arrived once as the index names it, and this version could not use it (BC10)" };\n', ""],
  ["BJ2: a row that is not cleared is fetched for the published file", "    if (!row.cleared && !forTests) {", "    if (!row.cleared && forTests) {"],
  ["BJ2: the file for test builds is handed on for the index", '    else if (forTests) publish = { new: true, why: "a file for test builds, which goes to no host and into no release (BJ2)" };\n', ""],
  ["BJ3: a list that could not be fetched empties the file", '    if (!got || got.failed) hold("it could not be fetched (BJ3)");', '    if (!got || got.failed) out.push({ id: row.id, from: "nothing", text: null, why: "" });'],
  ["BJ3: a list that came without encryption is taken", '    else if (!got.https) hold("it did not come over an encrypted connection (BJ3)");\n', ""],
  ["BJ4: another list's title is taken", '    else if (got.title !== row.name) hold("its header names another list (BJ4)");\n', ""],
  ["BJ4: a changed licence line is not noticed", '    else if (got.licenceLine !== row.licenceLine) hold("the licence line in its header has changed (BJ4)");\n', ""],
  ["BJ4: a changed licence page is not noticed", '    else if (got.stated !== row.stated) hold("what stands at the address where its licence is stated has changed (BJ4)");\n', ""],
  ["BJ5: a list that lost most of its rules is taken", "  shrink: 0.5,", "  shrink: 0.3,"],
  ["BJ5: a list three times as long is taken", "  grow: 2,", "  grow: 4,"],
  ["BJ6: the job's own requests are not tried on a new copy", '      if (entry.from !== "today" || keeps(base(entry))) continue;', '      if (entry.from !== "today" || entry.text !== null) continue;'],
  ["BJ6: the last good copies are not tried first", "  if (base(null).length > 0 && !keeps(base(null))) {", "  if (base(null).length < 0) {"],
  ["BJ6: a file is published although the job's requests come out wrong", "    else if (!keeps(texts)) publish = {", "    else if (texts === null) publish = {"],
  ["BJ7: a held list is nobody's decision for a month", "  heldDays: 14,", "  heldDays: 30,"],
  ["BJ8: a file is published although nothing changed", "    else if (whole === previous.sha256) publish = {", "    else if (whole === null) publish = {"],
  ["BJ8: a corrected row does not reach the file", 'JSON.stringify([shown, texts, notices ? sha256(notices) : ""])', "JSON.stringify([texts])"],
  ["BQ2: the icon is fetched without a question", '    asked: "own",\n    as: "an image",', '    asked: "never",\n    as: "an image",'],
  ["BQ2: a row of section 3.5 of own requests is missing", '    id: "report",\n    ownRequestsRow: "A report that', '    id: "report",\n    ownRequestsRow: "A report which'],
  ["BQ3: a stop while reading ahead is counted", '    counted: "later",', '    counted: "tab",'],
  ["BQ4: a preflight goes out for a stopped request", '    const stopped = step.answer === "stop";', '    const stopped = step.answer === "stop";\n    if (stopped && step.needsPreflight) sent += 1;'],
  ["BQ4: a preflight is a question of its own", '    asked: "with",', '    asked: "own",'],
  ["BQ5: the tab's own document is stopped and counted", '    if (step.request === "document") {', '    if (step.request === "no such thing") {'],
  ["BQ6: a stopped refresh is counted", '    counted: "never",\n    today: "Asked again', '    counted: "tab",\n    today: "Asked again'],
  ["BQ8: a stopped request still goes out", "    if (!stopped && !step.fromKept) sent +=", "    if (!step.fromKept) sent +="],
  ["BQ10: a service worker's stop is counted in a tab", '    counted: "total",', '    counted: "tab",'],
  ["SE4: the blocker is asked although blocking is off for the site", "      if (!step.fromKept) sent += 1 + (step.needsPreflight ? 1 : 0); // SE4: the blocker is not asked\n      continue;", "      asked += 1;\n      continue;"],
  // changed after the legal review: the faults from here on are new
  ["BL5: a list ships although the things the answers ask for are not built", "  if (built !== true) return { may: false, why: \"no: its questions have written answers, and the things those answers ask for are not built (BL5)\" };\n", ""],
  ["BL5: the things the answers ask for count as built today", "export const BUILT_TODAY = false;", "export const BUILT_TODAY = true;"],
  ["BL5: a question counts as open today", "export const ANSWERED_TODAY = new Set([1, 2, 3, 4, 5, 6, 7, 8, 9]);", "export const ANSWERED_TODAY = new Set([1, 2, 3, 4, 5, 7, 8, 9]);"],
  ["BL7: a rule that withdraws another need not say where it comes from", "    if (withdraws && !others.some((name) =>", "    if (false && !others.some((name) =>"],
  ["BL7: the list a withdrawn rule comes from is named without its licence", "  return at >= 0 && /^[^()]+\\)/.test(comment.slice(at + words.length));", "  return at >= 0;"],
  ["BL7: any list may be named for a withdrawn rule", "!others.some((name) => namesList(lines[i - 1] ?? \"\", name))", "!(lines[i - 1] ?? \"\").includes(\"a rule of \")"],
  ["BL8: the page has no copyright line", "    out.push(list.name, `  ${list.copyright}`);", "    out.push(list.name);"],
  ["BL8: the page does not say which rules are used", "as it was on ${day}. ${PAGE_WORDS.used}`, `  The files", "as it was on ${day}.`, `  The files"],
  ["BL8: the page does not say where a list's files are", ", `  The files it is put together from: ${list.files_at}`);", ");"],
  ["BL8: the page leaves out the address of a second licence", "      if (list.second_licence_at) out.push(`  Its second licence: ${list.second_licence_at}`);\n", ""],
  ["BL8: the page keeps the sentence it had before", "  used: \"Passed on unchanged. This browser uses its rules that stop a request or let one go, and no others.\",", "  used: \"In this browser unchanged.\","],
  ["BL8: the page has no button for the licence text", "  out.push(PAGE_WORDS.button);\n", ""],
  ["BL8: the page has lost a sentence of its opening", " Their publishers have nothing to do with this browser and have not approved it. The lists come without", " The lists come without"],
  ["BF2: the notices stand after the lists", "parts.notices, ...bodies]);", "...bodies, parts.notices]);"],
  ["BF4: the table of contents does not give the SHA-256 of the notices", "notices: { length: parts.notices.length, sha256: sha256(parts.notices) },", "notices: { length: parts.notices.length, sha256: \"\" },"],
  ["BF4: a list's entry has no copyright line", "      copyright: list.copyright,\n", ""],
  ["BF4: a list's entry does not say where its files are", "      files_at: list.files_at,\n", ""],
  ["BF4: a list's entry leaves out its second licence", "      ...(list.second_licence_at ? { second_licence_at: list.second_licence_at } : {}),\n", ""],
  ["BC5: a file without notices is used", "  if (!isRecord(contents.notices) || !Number.isInteger(contents.notices.length) || contents.notices.length < 1 || typeof contents.notices.sha256 !== \"string\") {", "  if (contents.notices === undefined) contents.notices = { length: 0, sha256: sha256(Buffer.alloc(0)) };\n  if (false) {"],
  ["BC5: empty notices are enough", "|| contents.notices.length < 1 ||", "||"],
  ["BC5: the lengths leave the notices out", "  at += contents.notices.length;\n", ""],
  ["BC5: the SHA-256 of the notices is not compared", "  if (sha256(noticeBytes) !== contents.notices.sha256) return no(\"BC5\", \"its notices are not those that its table of contents names (BC5)\");\n", ""],
  ["BC5: notices that run past the end of the file are read", "  if (at + contents.notices.length > unpacked.length) return lengths;\n", ""],
  ["BC6: notices that are not text are used", "notices = new TextDecoder(\"utf-8\", { fatal: true })", "notices = new TextDecoder(\"utf-8\", { fatal: false })"],
  ["BC6: a list without a copyright line is used", "const SHOWN_FIELDS = [\"name\", \"publisher\", \"copyright\", \"licence\",", "const SHOWN_FIELDS = [\"name\", \"publisher\", \"licence\","],
  ["BC6: a list is used although the file does not say where its files are", "\"licence_at\", \"source\", \"files_at\"];\n\n// BF2 to BF5", "\"licence_at\", \"source\"];\n\n// BF2 to BF5"],
  ["BC6: a second licence without an address is let through", " || (list.second_licence_at !== undefined && !isWebAddress(list.second_licence_at))", ""],
  ["BJ8: the notices are written whatever the licence text is", "  if (licence.length !== expected.bytes || sha256(licence) !== expected.sha256) throw new Error(\"the licence text that the job holds is not the expected one\");\n", ""],
  ["BJ8: only the length of the licence text is compared", "  if (licence.length !== expected.bytes || sha256(licence) !== expected.sha256) throw", "  if (licence.length !== expected.bytes) throw"],
  ["BJ8: the notices are written for a row that lacks a value", "    if (NOTICE_FIELDS.some((field) => typeof row[field] !== \"string\" || row[field] === \"\")) throw new Error(`the row of ${row.id} lacks something that the notices name`);\n", ""],
  ["BJ8: a row without its second licence is written all the same", "    if (TWO_LICENCES.has(row.publisher) && !isWebAddress(row.second_licence_at)) throw new Error(`the row of ${row.id} lacks something that the notices name`);\n", ""],
  ["BJ8: a publisher without a paragraph gets another publisher's", "    const form = NOTICE_PARAGRAPHS[row.publisher];", "    const form = NOTICE_PARAGRAPHS[row.publisher] ?? Object.values(NOTICE_PARAGRAPHS)[1];"],
  ["BJ8: a list that is not in the file has a paragraph", "      notices = buildNotices(inTheFile, licenceText, { expected, ...(contact ? { contact } : {}) });", "      notices = buildNotices(rows, licenceText, { expected, ...(contact ? { contact } : {}) });"],
  ["BJ8: the notices end without the licence text", "  return Buffer.concat([Buffer.from(`${out.join(\"\\n\")}\\n`, \"utf8\"), licence]);", "  return Buffer.from(`${out.join(\"\\n\")}\\n`, \"utf8\");"],
  ["BJ8: the notices promise a warranty", "\"The lists come WITHOUT ANY WARRANTY, to the extent", "\"The lists come with a warranty, to the extent"],
  ["BJ8: the notices have lost a sentence of their opening", " Each list is a separate work under its own licence. Standing in one file", " Standing in one file"],
  ["BJ8: the lines of the notices are 120 characters long", "export const NOTICE_WIDTH = 78;", "export const NOTICE_WIDTH = 120;"],
  ["BJ8: an address in the notices is cut at the end of a line", "    if (line.length > indent.length && line.length + 1 + word.length > NOTICE_WIDTH) {", "    if (line.length + 1 + word.length > NOTICE_WIDTH && word.length > 40) {\n      lines.push(line + \" \" + word.slice(0, 20));\n      line = indent + word.slice(20);\n      continue;\n    }\n    if (line.length > indent.length && line.length + 1 + word.length > NOTICE_WIDTH) {"],
  ["BJ8: the paragraph of uBlock filters does not say where the list was copied from", "    `Copied unchanged from: ${row.source}`,\n    \"That is the form in which", "    \"That is the form in which"],
  ["BJ8: the paragraph of EasyList does not give its second licence", "    `The Creative Commons licence: ${row.second_licence_at}`,\n", ""],
  ["BJ8: the paragraph of the makers' own list does not give its licence's address", "\"Licensed under the Mozilla Public License 2.0.\", `The licence: ${row.licence_at}`,", "\"Licensed under the Mozilla Public License 2.0.\","],
  ["BJ8: the notices do not say where questions go", "  out.push(...wrap(`${NOTICE_WORDS.questions} ${contact}`), \"\", NOTICE_WORDS.divider, \"\");", "  out.push(NOTICE_WORDS.divider, \"\");"],
  ["BJ8: the notices have no dividing line before the licence text", "  out.push(...wrap(`${NOTICE_WORDS.questions} ${contact}`), \"\", NOTICE_WORDS.divider, \"\");", "  out.push(...wrap(`${NOTICE_WORDS.questions} ${contact}`), \"\");"],
  ["BJ8: a file is published although the notices could not be written", "    else if (noNotices) publish = { new: false, why: `the notices cannot be written: ${noNotices}, and a person looks (BJ8)` };\n", ""],
  ["BJ8: the licence text that is expected is another one", "sha256: \"3972dc9744f6499f0f9b2dbf76696f2ae7ad8af9b23dde66d6af86c9dfb36986\",", "sha256: \"0000dc9744f6499f0f9b2dbf76696f2ae7ad8af9b23dde66d6af86c9dfb36986\","],
  ["BJ11: a copy is taken although the state of the repository could not be read", "    else if (row.stateOf && !got.repositoryState) hold(\"the state of its publisher's repository at that moment could not be read (BJ11)\");\n", ""],
  ["BJ11: the state of the repository is not written down", "state: row.stateOf ? got.repositoryState : null });", "state: null });"],
  ["BJ11: the record forgets the state of a copy that is passed on again", "(previous.lists.find((list) => list.id === entry.id)?.state ?? null)", "null"],
  ["BJ11: the makers are not told about a repository", ".filter(([, copy]) => !copy.updated)", ".filter(([, copy]) => copy.updated === null)"],
  ["BJ9: a file that is still offered may be thrown away", "  if (offers.some((offer) => offer.until === null)) return null;\n", "  offers = offers.filter((offer) => offer.until !== null);\n  if (offers.length === 0) return null;\n"],
  ["BJ9: the three years run from the first day a file stopped being offered", ".sort().pop(), KEEP.fileYears);", ".sort().shift(), KEEP.fileYears);"],
  ["BJ9: a published file is kept for two years", "fileYears: 3,", "fileYears: 2,"],
  ["BJ9: the job's record is kept for five years", "recordYears: 10 }", "recordYears: 5 }"],
  ["BT7: a release goes out with the lists built into the program", "  if (programs.some((program) =>", "  if (false && programs.some((program) =>"],
  ["BT7: only the whole lists file is looked for in the program", "program.bytes.includes(file) || result.texts.some((text) => program.bytes.includes(Buffer.from(text, \"utf8\")))", "program.bytes.includes(file)"],
  ["BT7: only single lists are looked for in the program", "program.bytes.includes(file) || result.texts.some(", "result.texts.some("],
  ["BT7: a release goes out with a compiled copy of the lists", "  if (pkg.files.some((entry) => entry.kind === \"compiled-lists\")) problems.push(", "  if (false) problems.push("],
  ["BT7: a release goes out with a list whose row is not cleared", "    if (!row || !row.cleared) problems.push(", "    if (!row) problems.push("],
  ["BT7: a release goes out with notices that lack the licence text", "  if (end.length !== expected.bytes || sha256(end) !== expected.sha256) problems.push(\"the notices in the lists file do not end with the licence text (BF2)\");\n", ""],
  ["BT7: a release goes out with notices that lack a list's paragraph", "    if (!result.notices.includes(`\\n${list.name}\\n  ${wrap(list.copyright, \"  \")[0].trim()}`)) problems.push(", "    if (false) problems.push("],
  ["BT7: a release goes out with a PLACEHOLDER left", "includes(\"PLACEHOLDER\") || JSON.stringify(result.lists).includes(\"PLACEHOLDER\")", "includes(\"NO SUCH WORD\") || JSON.stringify(result.lists).includes(\"NO SUCH WORD\")"],
  ["BT7: a PLACEHOLDER in the notices alone passes", "  if (result.notices.slice(0, Math.max(0, result.notices.length - expected.bytes)).includes(\"PLACEHOLDER\") || JSON", "  if (JSON"],
  ["BT7: a PLACEHOLDER in the table of contents alone passes", " || JSON.stringify(result.lists).includes(\"PLACEHOLDER\")) problems.push(", ") problems.push("],
  ["BT7: any file among the licence texts will do", "(entry) => entry.kind === \"licence-text\" && entry.bytes.length === expected.bytes && sha256(entry.bytes) === expected.sha256)", "(entry) => entry.kind === \"licence-text\")"],
  ["BT7: the package's licence field is not read", "  if (pkg.licenceField !== null) {", "  if (pkg.licenceField === undefined) {"],
  ["BT7: the licence field need not name EasyList's two licences", "\": \"(GPL-3.0-or-later OR CC-BY-SA-3.0)\",", "\": \"MPL-2.0\","],
  ["BT7: the SHA-256 of the lists file need not be in the component list", "  if (!pkg.components.includes(sha256(file))) problems.push(", "  if (false) problems.push("],
  ["BT7: two lists files in one package pass", "  if (lists.length !== 1) return [\"the lists file is not in the package as one file of its own (BJ10)\"];", "  if (lists.length < 1) return [\"the lists file is not in the package as one file of its own (BJ10)\"];"],
  // From the second reading (see the top of this file)
  ["BL5: anything truthy counts as built (second reading, F01)", "if (built !== true) return { may: false, why: \"no: its questions have", "if (!built) return { may: false, why: \"no: its questions have"],
  ["BL5: the last question of a list need not be answered (second reading, F02)", "const open = candidate.questions.filter((question) => !answered.has(question));", "const open = candidate.questions.slice(0, -1).filter((question) => !answered.has(question));"],
  ["BL5: a list that was not taken may ship (second reading, F04)", "  if (!inFirstFile(candidate).in) return { may: false, why: inFirstFile(candidate).why };", "  if (candidate.passOn !== \"yes\") return { may: false, why: inFirstFile(candidate).why };"],
  ["BL5: today, question 9 is not answered (and a question 10 is) (second reading, F05)", "export const ANSWERED_TODAY = new Set([1, 2, 3, 4, 5, 6, 7, 8, 9]);", "export const ANSWERED_TODAY = new Set([1, 2, 3, 4, 5, 6, 7, 8, 10]);"],
  ["BL5: the reason names every question of the list, not the open ones (second reading, F06)", "${open.join(\", \")} of section 12", "${candidate.questions.join(\", \")} of section 12"],
  ["BL7: only the first list of the file may be named (second reading, F11)", "!others.some((name) =>", "!others.slice(0, 1).some((name) =>"],
  ["BL7: with no other list named, a withdrawn rule may come from anywhere (second reading, F13)", "    if (withdraws && !others.some(", "    if (withdraws && others.length > 0 && !others.some("],
  ["BL7: a line that withdraws a rule which lets go need not say where it comes from (second reading, F15)", "    if (withdraws && !others.some(", "    if (withdraws && !line.startsWith(\"@@\") && !others.some("],
  ["BL7: `badfilter` after another option is not taken for a withdrawal (second reading, F16)", "const withdraws = /[,$]badfilter\\b/.test(line);", "const withdraws = /\\$badfilter\\b/.test(line);"],
  ["BL8: only the first list's second licence is shown (second reading, F17)", "      if (list.second_licence_at) out.push(", "      if (list.second_licence_at && list === lists[0]) out.push("],
  ["BL8: every second licence shows the first list's address (second reading, F18)", "Its second licence: ${list.second_licence_at}", "Its second licence: ${lists[0].second_licence_at}"],
  ["BL8: the last list is taken for the makers' own, whatever it is (second reading, F19)", "    if (list.id === \"own\") {", "    if (list === lists[lists.length - 1]) {"],
  ["BJ8: a long first word of an indented line leaves a line of spaces (second reading, F26)", "    if (line.length > indent.length && line.length + 1", "    if (line.length > 0 && line.length + 1"],
  ["BJ8: a word longer than a line (an address) is cut (second reading, F27)", "    line += (line.length > indent.length ? \" \" : \"\") + word;", "    let rest = word;\n    while (line.length === indent.length && indent.length + rest.length > NOTICE_WIDTH) {\n      lines.push(indent + rest.slice(0, NOTICE_WIDTH - indent.length));\n      rest = rest.slice(NOTICE_WIDTH - indent.length);\n    }\n    line += (line.length > indent.length ? \" \" : \"\") + rest;"],
  ["BJ8: the width is counted in bytes, not characters (second reading, F29)", "line.length + 1 + word.length > NOTICE_WIDTH", "Buffer.byteLength(line) + 1 + Buffer.byteLength(word) > NOTICE_WIDTH"],
  ["BJ8: with no expected text named, buildNotices takes any licence text (second reading, F30)", "{ expected = LICENCE_TEXT, contact =", "{ expected = { bytes: Buffer.from(licenceText).length, sha256: sha256(Buffer.from(licenceText)) }, contact ="],
  ["BJ8: a row with an empty source gets a paragraph (second reading, F32)", "const NOTICE_FIELDS = [\"name\", \"publisher\", \"copyright\", \"licence_at\", \"source\", \"files_at\"];", "const NOTICE_FIELDS = [\"name\", \"publisher\", \"copyright\", \"licence_at\", \"files_at\"];"],
  ["BJ8: a row with no licence address gets a paragraph (second reading, F33)", "const NOTICE_FIELDS = [\"name\", \"publisher\", \"copyright\", \"licence_at\", \"source\", \"files_at\"];", "const NOTICE_FIELDS = [\"name\", \"publisher\", \"copyright\", \"source\", \"files_at\"];"],
  ["BJ8: a row with no name gets a paragraph (second reading, F34)", "const NOTICE_FIELDS = [\"name\", \"publisher\", \"copyright\", \"licence_at\", \"source\", \"files_at\"];", "const NOTICE_FIELDS = [\"publisher\", \"copyright\", \"licence_at\", \"source\", \"files_at\"];"],
  ["BJ8: a row with an empty files_at gets a paragraph (second reading, F35)", "const NOTICE_FIELDS = [\"name\", \"publisher\", \"copyright\", \"licence_at\", \"source\", \"files_at\"];", "const NOTICE_FIELDS = [\"name\", \"publisher\", \"copyright\", \"licence_at\", \"source\"];"],
  ["BJ8: only the first row is looked at for missing values (second reading, F36)", "    if (NOTICE_FIELDS.some((field) =>", "    if (row === rows[0] && NOTICE_FIELDS.some((field) =>"],
  ["BF4: a list's second licence is written only if the first list has one (second reading, F46)", "...(list.second_licence_at ? { second_licence_at: list.second_licence_at } : {}),", "...(lists[0].second_licence_at ? { second_licence_at: list.second_licence_at } : {}),"],
  ["BF4: every second licence is the first list's (second reading, F47)", "...(list.second_licence_at ? { second_licence_at: list.second_licence_at } : {}),", "...(list.second_licence_at ? { second_licence_at: lists[0].second_licence_at } : {}),"],
  ["BF4: the length of the notices is given in characters, not bytes (second reading, F48)", "notices: { length: parts.notices.length,", "notices: { length: parts.notices.toString(\"utf8\").length,"],
  ["BF4 (old): the length of a list is given in characters, not bytes (second reading, F49)", "      length: bodies[i].length,", "      length: list.text.length,"],
  ["BC6: a list whose entry is missing altogether (not empty) is used (second reading, F52)", "SHOWN_FIELDS.some((field) => typeof list[field] !== \"string\" || list[field] === \"\")", "SHOWN_FIELDS.some((field) => list[field] === \"\")"],
  ["BC6: the last list need not have what is shown (second reading, F53)", "    if (SHOWN_FIELDS.some(", "    if (i < contents.lists.length - 1 && SHOWN_FIELDS.some("],
  ["BC6: the makers' own list need not have what is shown (second reading, F54)", "    if (SHOWN_FIELDS.some(", "    if (list.id !== \"own\" && SHOWN_FIELDS.some("],
  ["BC6 (old): a list without a name is used (second reading, F55)", "const SHOWN_FIELDS = [\"name\", \"publisher\", \"copyright\", \"licence\", \"licence_at\", \"source\", \"files_at\"];", "const SHOWN_FIELDS = [\"publisher\", \"copyright\", \"licence\", \"licence_at\", \"source\", \"files_at\"];"],
  ["BC6 (old): a list without a publisher is used (second reading, F56)", "const SHOWN_FIELDS = [\"name\", \"publisher\", \"copyright\", \"licence\", \"licence_at\", \"source\", \"files_at\"];", "const SHOWN_FIELDS = [\"name\", \"copyright\", \"licence\", \"licence_at\", \"source\", \"files_at\"];"],
  ["BC6 (old): a list without the address of its licence is used (second reading, F57)", "const SHOWN_FIELDS = [\"name\", \"publisher\", \"copyright\", \"licence\", \"licence_at\", \"source\", \"files_at\"];", "const SHOWN_FIELDS = [\"name\", \"publisher\", \"copyright\", \"licence\", \"source\", \"files_at\"];"],
  ["BC6 (old): a list without a source is used (second reading, F58)", "const SHOWN_FIELDS = [\"name\", \"publisher\", \"copyright\", \"licence\", \"licence_at\", \"source\", \"files_at\"];", "const SHOWN_FIELDS = [\"name\", \"publisher\", \"copyright\", \"licence\", \"licence_at\", \"files_at\"];"],
  ["BC6: a second licence address may be of any scheme (second reading, F59)", "/^https?:$/.test(new URL(text).protocol)", "new URL(text).protocol !== \"\""],
  ["BC6: only the first list's second licence has to be an address (second reading, F60)", " || (list.second_licence_at !== undefined && !isWebAddress(", " || (i === 0 && list.second_licence_at !== undefined && !isWebAddress("],
  ["BC6: an empty or null second licence is let through (second reading, F61)", "(list.second_licence_at !== undefined && !isWebAddress(", "(list.second_licence_at && !isWebAddress("],
  ["BC5: notices of one byte are not read (second reading, F62)", "|| contents.notices.length < 1 ||", "|| contents.notices.length < 2 ||"],
  ["BC5: the length of the notices need not be a whole number (second reading, F64)", "!isRecord(contents.notices) || !Number.isInteger(contents.notices.length) || contents.notices.length < 1", "!isRecord(contents.notices) || contents.notices.length < 1"],
  ["BC5/BC6: whether the notices are text is asked before the table of contents is done with (second reading, F65)", "  const noticeBytes = unpacked.subarray(at, at + contents.notices.length);\n", "  const noticeBytes = unpacked.subarray(at, at + contents.notices.length);\n  try {\n    new TextDecoder(\"utf-8\", { fatal: true }).decode(noticeBytes);\n  } catch {\n    return no(\"BC6\", \"its notices are not text (BC6)\");\n  }\n"],
  ["BC5: notices that end exactly where the file ends are not read (second reading, F67)", "  if (at + contents.notices.length > unpacked.length) return lengths;", "  if (at + contents.notices.length >= unpacked.length) return lengths;"],
  ["BC6: only the first 1,024 bytes of the notices have to be text (second reading, F69)", "notices = new TextDecoder(\"utf-8\", { fatal: true }).decode(noticeBytes);", "new TextDecoder(\"utf-8\", { fatal: true }).decode(noticeBytes.subarray(0, 1024));\n    notices = noticeBytes.toString(\"utf8\");"],
  ["BJ11: a state is written down for a list whose row names no repository (second reading, F73)", "state: row.stateOf ? got.repositoryState : null });", "state: got.repositoryState ?? null });"],
  ["BJ11: a copy that BJ6 puts back keeps today's repository state in the record (second reading, F74)", "state: entry.from === \"today\" ? (entry.state ?? null) : (previous", "state: entry.state !== undefined ? (entry.state ?? null) : (previous"],
  ["BJ11: a held list gets the state of whichever earlier list has one (second reading, F75)", "(previous.lists.find((list) => list.id === entry.id)?.state ?? null)", "(previous.lists.find((list) => list.state)?.state ?? null)"],
  ["BJ9/BJ11: the record holds the SHA-256 of the list's id, not of its text (second reading, F76)", "sha256: sha256(Buffer.from(entry.text, \"utf8\")), state:", "sha256: sha256(Buffer.from(entry.id, \"utf8\")), state:"],
  ["BJ11: the record says every copy is today's (second reading, F77)", "({ id: entry.id, from: entry.from, sha256:", "({ id: entry.id, from: \"today\", sha256:"],
  ["BJ11: nothing is written down of a run that publishes nothing (second reading, F78)", "notices: publish.new ? notices : null, record, told };", "notices: publish.new ? notices : null, record: publish.new ? record : [], told };"],
  ["BJ11: the makers are told about a repository only when a file is published (second reading, F79)", "const told = Object.entries(repositories).filter(", "const told = (publish.new ? Object.entries(repositories) : []).filter("],
  ["BJ11: a repository of which nothing is said counts as up to date (second reading, F80)", ".filter(([, copy]) => !copy.updated)", ".filter(([, copy]) => copy.updated === false)"],
  ["BJ8: a held list with no last good copy has a paragraph and a line in what is shown (second reading, F81)", "out.some((entry) => entry.id === row.id && entry.text !== null));", "out.some((entry) => entry.id === row.id && entry.from !== \"not fetched\"));"],
  ["BJ8: changed notices alone do not make a new file (second reading, F82)", "JSON.stringify([shown, texts, notices ? sha256(notices) : \"\"])", "JSON.stringify([shown, texts])"],
  ["BJ11: an unchanged copy is taken although the repository state could not be read (second reading, F83)", "    else if (row.stateOf && !got.repositoryState) hold(", "    else if (row.stateOf && !got.repositoryState && got.text !== before?.text) hold("],
  ["BJ9: a file that was offered nowhere may be thrown away at once (second reading, F91)", "throw new Error(\"a published file was offered somewhere\")", "return \"2000-01-01\""],
  ["BJ9: three years after 29 February is a day that does not exist (second reading, F92)", "return date.toISOString().slice(0, 10);", "return `${Number(day.slice(0, 4)) + years}${day.slice(4)}`;"],
  ["BT7: the lists file need not be the one the build wrote down (second reading, F98)", "checkFile(file, { named: pkg.named })", "checkFile(file, { named: { ...pkg.named, length: file.length, sha256: sha256(file) } })"],
  ["BT7: only the first program file is searched for lists (second reading, F99)", "  if (programs.some((program) =>", "  if (programs.slice(0, 1).some((program) =>"],
  ["BT7: only the first list is looked for in the program (second reading, F100)", "|| result.texts.some((text) => program.bytes.includes(", "|| result.texts.slice(0, 1).some((text) => program.bytes.includes("],
  ["BT7: the row of the last list need not be cleared (second reading, F101)", "  for (const list of result.lists) {\n    const row = rows.find(", "  for (const list of result.lists.slice(0, -1)) {\n    const row = rows.find("],
  ["BT7: a list with no row at all passes (second reading, F102)", "    if (!row || !row.cleared) problems.push(", "    if (row && !row.cleared) problems.push("],
  ["BT7: the row is found by its place in the table, not by the list's id (second reading, F103)", "const row = rows.find((entry) => entry.id === list.id);", "const row = rows[result.lists.indexOf(list)];"],
  ["BT7: a row that does not say whether it is cleared passes (second reading, F104)", "    if (!row || !row.cleared) problems.push(", "    if (!row || row.cleared === false) problems.push("],
  ["BT7: a list's name on a line of its own is taken for its paragraph (second reading, F105)", "`\\n${list.name}\\n  ${wrap(list.copyright, \"  \")[0].trim()}`", "`\\n${list.name}\\n`"],
  ["BT7: the makers' own list needs no paragraph (second reading, F106)", "    if (!result.notices.includes(", "    if (list.id !== \"own\" && !result.notices.includes("],
  ["BT7: a PLACEHOLDER in the table of contents is found only in a copyright line (second reading, F107)", "JSON.stringify(result.lists).includes(\"PLACEHOLDER\")", "result.lists.some((list) => list.copyright.includes(\"PLACEHOLDER\"))"],
  ["BT7: only the first of the package's licence texts is looked at (second reading, F108)", "if (!pkg.files.some((entry) => entry.kind === \"licence-text\" && entry.bytes.length", "if (![pkg.files.find((entry) => entry.kind === \"licence-text\")].some((entry) => entry && entry.bytes.length"],
  ["BT7: the licence text may be any file of the package (second reading, F109)", "entry.kind === \"licence-text\" && entry.bytes.length === expected.bytes", "entry.bytes.length === expected.bytes"],
  ["BT7: an empty licence field passes (second reading, F110)", "  if (pkg.licenceField !== null) {", "  if (pkg.licenceField) {"],
  ["BT7: `GPL-3.0` will do for GPL-3.0-only (second reading, F112)", "\"GNU General Public License version 3\": \"GPL-3.0-only\",", "\"GNU General Public License version 3\": \"GPL-3.0\","],
  ["BT7: EasyList's identifier has lost its Creative Commons half (second reading, F113)", "\": \"(GPL-3.0-or-later OR CC-BY-SA-3.0)\",", "\": \"GPL-3.0-or-later\","],
  ["BT7: `MPL` will do for MPL-2.0 (second reading, F114)", "\"Mozilla Public License 2.0\": \"MPL-2.0\",", "\"Mozilla Public License 2.0\": \"MPL\","],
  ["BT7: the SHA-256 of the lists file has to be the first in the component list (second reading, F120)", "if (!pkg.components.includes(sha256(file)))", "if (pkg.components[0] !== sha256(file))"],
  ["BT7: a PLACEHOLDER in the notices is found only from the line about questions on (second reading, F122)", "result.notices.slice(0, Math.max(0, result.notices.length - expected.bytes)).includes(\"PLACEHOLDER\")", "result.notices.slice(Math.max(0, result.notices.lastIndexOf(\"Questions about\")), Math.max(0, result.notices.length - expected.bytes)).includes(\"PLACEHOLDER\")"],
  ["BT7: a compiled copy of the lists is found only if it is the last file of the package (second reading, R01)", "if (pkg.files.some((entry) => entry.kind === \"compiled-lists\")) problems.push(", "if (pkg.files[pkg.files.length - 1].kind === \"compiled-lists\") problems.push("],
  ["BF2: notices of a file that holds the makers' own list alone end without the licence text (second reading, R12)", "  return Buffer.concat([Buffer.from(`${out.join(\"\\n\")}\\n`, \"utf8\"), licence]);", "  return Buffer.concat([Buffer.from(`${out.join(\"\\n\")}\\n`, \"utf8\"), rows.every((row) => row.publisher === \"The makers of this browser\") ? Buffer.alloc(0) : licence]);"],
  ["BC5: a table of contents whose `notices` is null stops the browser instead of being refused (second reading, R19)", "  if (!isRecord(contents.notices) || !Number.isInteger(", "  if (contents.notices === undefined || !Number.isInteger("],
  ["BC6: an entry that is a number, not a text, is shown (second reading, R45)", "SHOWN_FIELDS.some((field) => typeof list[field] !== \"string\" || list[field] === \"\")", "SHOWN_FIELDS.some((field) => !list[field])"],
  ["BJ8: a row whose name is missing altogether gets a paragraph (second reading, R46)", "NOTICE_FIELDS.some((field) => typeof row[field] !== \"string\" || row[field] === \"\")", "NOTICE_FIELDS.some((field) => row[field] === \"\")"],
  ["BC5: the SHA-256 of the notices need not be there as text (second reading, R47)", " || typeof contents.notices.sha256 !== \"string\") {", ") {"],
  ["BC5: whether notices are named is asked after the date (second reading, R48)", "    return no(\"BC5\", \"its table of contents names no notices (BC5)\");\n  }\n  if (contents.date !== named.date) return no(\"BC5\", \"its date is not the one the index names (BC5)\");\n", "    if (contents.date !== named.date) return no(\"BC5\", \"its date is not the one the index names (BC5)\");\n    return no(\"BC5\", \"its table of contents names no notices (BC5)\");\n  }\n  if (contents.date !== named.date) return no(\"BC5\", \"its date is not the one the index names (BC5)\");\n"],
  ["BL7: any earlier line of the list may name the list, not the comment before (second reading, F08)", "namesList(lines[i - 1] ?? \"\", name)", "namesList(lines.slice(0, i).join(\"\\n\"), name)"],
  ["BL7: the name of the list in any case of letters (second reading, F14)", "  const at = comment.indexOf(words);", "  const at = comment.toLowerCase().indexOf(words.toLowerCase());"],
  ["BJ8: with no expected text named, the job takes any licence text (second reading, F31)", "licenceText, expected = LICENCE_TEXT, repositories = {}, contact })", "licenceText, expected = { bytes: Buffer.from(licenceText ?? \"\").length, sha256: sha256(Buffer.from(licenceText ?? \"\")) }, repositories = {}, contact })"],
  ["BT7: a list whose licence has no identifier passes (second reading, F111)", "if (!id || !fieldTerms(pkg.licenceField).includes(id))", "if (id && !fieldTerms(pkg.licenceField).includes(id))"],
  ["BT7: the licence field is searched for an identifier as a piece of text (second reading, O4)", "!fieldTerms(pkg.licenceField).includes(id)) problems.push(", "!pkg.licenceField.includes(id)) problems.push("],
  ["BJ8: the job cannot be told where questions go (second reading, O5)", "{ expected, ...(contact ? { contact } : {}) }", "{ expected }"],
];

let missed = 0;
let byOutput = 0;
let byError = 0;
const modelPath = join(here, "fault-model.mjs");
const examplesPath = join(here, "fault-examples.mjs");
try {
  writeFileSync(examplesPath, examples);
  for (const [name, from, to] of FAULTS) {
    const count = model.split(from).length - 1;
    if (count !== 1) {
      console.log(`CANNOT BREAK (found ${count} times): ${name}`);
      missed += 1;
      continue;
    }
    writeFileSync(modelPath, model.replace(from, to));
    const run = spawnSync(process.execPath, [examplesPath], { cwd: here, encoding: "utf8" });
    if (run.status === 0 && run.stdout === expected) {
      console.log(`NOT NOTICED: ${name}`);
      missed += 1;
    } else if (run.status === 0) {
      console.log(`noticed: ${name}  [no check failed; the output is not that of expected.txt]`);
      byOutput += 1;
    } else {
      const problem = /PROBLEM: (.*)/.exec(run.stdout);
      if (!problem) byError += 1;
      console.log(`noticed: ${name}  [${problem ? problem[1].slice(0, 90) : "the model stopped"}]`);
    }
  }
} finally {
  for (const path of [modelPath, examplesPath]) {
    try {
      unlinkSync(path);
    } catch {
      // it was never written
    }
  }
}
console.log(`${FAULTS.length} faults, ${FAULTS.length - missed} noticed: ${FAULTS.length - missed - byOutput - byError} by a check, ${byOutput} only by the comparison with expected.txt, ${byError} because the model stopped.`);
process.exitCode = missed === 0 ? 0 : 1;
