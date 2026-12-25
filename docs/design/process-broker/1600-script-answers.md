<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Check 61: the answer of a script that the embedder asked for (#1600)

`FinishJavaScriptEvaluation` names an evaluation by a number that the first process counts up, so a
process can guess the numbers of others. The constellation already used an answer only from the page
that it had sent the script to, and only once; it dropped any other without a word. Now such an
answer is a refusal, recorded and counted on the sender's record.

* Refused: a number that was not asked for, one that another page was asked for, and a second answer.
* Not refused: the answer of a page that the constellation has removed. Its scripts were answered
  with an error when it went, and the late answer is not used.
* Refused: an answer from any other page that the constellation does not know, such as a number
  that the process made and no page has had (`constellation::rule_named`).
* The embedder drops an answer that no script waits for, with a warning.

Code: `constellation::check_named`, `Pages::was_asked_to_evaluate`
(`components/constellation/process_pages.rs`). Tests:
`check_61_the_answer_of_a_script_that_was_not_asked_for_is_refused_and_counted`
(`preck/broker/tests/pages.rs`), `a_script_is_answered_by_the_page_that_was_asked`
(`process_pages.rs`).

This is one of the kinds of numbers that [#1600](https://github.com/preck-dev/project-sisu/issues/1600)
covers. The others are not dealt with on this page.
