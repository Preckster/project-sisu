<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Research plan: who the first users are, and a first usability test

- **Status:** proposed; nothing in it has been done with people yet
- **Date:** 19 December 2026
- **Issue:** [#81](https://github.com/Preckster/project-sisu/issues/81)
- **Builds on:** [the UX direction](ux-direction.md), section 4.4 and the owner's decisions of its section 7; [the first-run screen](first-run.md); [the requests the browser makes on its own](own-requests.md); [where a site's location comes from](location.md); and the specifications in [`ux/`](ux/)
- **Comes with:** [the interview guide](research-plan/interview-guide.md), [the consent sheet](research-plan/consent-sheet.md), [the call and the questions before a session](research-plan/recruiting.md), [the test script](research-plan/test-script.md), [the task cards](research-plan/task-cards.md), [the notes form](research-plan/notes-form.md), [the kit for the test computer](research-plan/kit/README.md) and [a walk through the tasks by machine](research-plan/pilot/README.md)

Nobody outside the project has used this browser, and nobody has been asked what they need from it. [Section 4.4 of the UX direction](ux-direction.md#44-who-it-is-for) says so itself: its four sketches of the people the browser is for are "working guesses". This plan says how to replace them with evidence: ten conversations with people who chose a browser for privacy, and a test in which five of them try the browser window as it is today.

It is written so that one person can run it with paper, a pen, a clock and a Windows computer. A person has to run it; the team that wrote it cannot. Everything that person reads out, hands over or fills in is in the folder [`research-plan/`](research-plan/), ready to print.

The plan could be checked against the browser but not against people. The tasks were walked through in the built window, by a script that moves a real pointer and presses real keys, and [section 7.4](#74-what-a-walk-through-the-window-showed) says what that showed. No person has yet sat in front of it.

## In brief

| Question | Answer |
| --- | --- |
| Who are the first users? | Not known. There are none today ([section 2](#2-what-is-known-today)). The working guess, to be tested, is a person who has changed browser once already because of privacy, uses Windows and reads English ([section 3](#3-who-the-first-users-are-the-guess-and-what-would-change-it)). |
| What is done to find out? | Interviews with eight to ten people about the browser they use now and how they came to it, 30 to 40 minutes each ([section 6](#6-the-interviews)). Then a usability test with five of them, about 50 minutes each ([section 7](#7-the-usability-test)). |
| Where do the people come from? | First from people the team knows at one remove, then from local groups, then from a public call. Six questions before a session decide who is invited. Nobody who works on the browser takes part ([section 4](#4-who-takes-part-and-where-they-come-from)). |
| How is consent recorded? | On a paper sheet, signed twice, one copy for the person. There is no sound, film or screen recording. Notes carry a number and no name ([section 5](#5-consent-and-what-is-kept)). One paragraph of the sheet is still a placeholder for the legal counsel; until it is replaced no session is held. |
| What are the tasks? | The five that the issue names: bring bookmarks in, open a site, find out what was blocked, let a site use the location once, find a setting. Two more that other documents asked for: the same site a week later in another town, and reporting a page that fails ([section 7.2](#72-the-tasks-and-what-is-measured)). |
| How is success measured? | One of four marks for each task and person: done alone, done after a wrong turn, done after a hint, not done. Each task has a written "done when". One time is taken, for the location task. No questionnaire ([section 7.2](#72-the-tasks-and-what-is-measured)). |
| Which build is tested? | One newer than release 0.2.0, which has no question for the location. No such release exists yet; the test download of the development branch has it, and a pre-release for the test is proposed ([section 7.1](#71-the-build-and-the-computer)). |
| What cannot be tested yet? | How much was blocked, because the build ships no blocking lists and blocks nothing; the first-run screen, the updater and the crash reports, which are not built; use with a screen reader ([section 7.3](#73-what-this-round-cannot-show)). |
| What did the walk by machine show? | All seven tasks can be done in the window. Ten things were seen that are likely to stop or mislead a person, among them: nothing on the screen leads to the settings or the bookmarks, the file of bookmarks has to be named by typing where it is, and a click on one tab and then on another moved the first tab ([section 7.4](#74-what-a-walk-through-the-window-showed)). |
| What happens with the notes? | Problems are listed with how many people met them and rated critical, major or minor by two people; the findings are published without names; section 4.4 of the UX direction is rewritten from them ([section 8](#8-from-notes-to-findings)). |
| What does the owner have to do? | Name the person who runs the sessions, say where a public call may be posted and whether there is a thank-you gift, and get the consent sheet's last paragraph from the legal counsel ([section 11](#11-for-the-owner)). |

## 1. What issue #81 asks for

The issue's goal is to "replace the assumptions of section 4.4 with evidence". It asks for three things, and this is where each is:

| Asked for | Where it is |
| --- | --- |
| An interview guide for eight to ten people who chose a browser for privacy | [The interview guide](research-plan/interview-guide.md); [section 6](#6-the-interviews) gives its reasons. |
| A test script of five tasks for the phase 2 browser, with a success measure for each | [The test script](research-plan/test-script.md), [the task cards](research-plan/task-cards.md) and [the notes form](research-plan/notes-form.md); [section 7.2](#72-the-tasks-and-what-is-measured) has the measure for each task. |
| Where the people come from, and how their consent is recorded | [Section 4](#4-who-takes-part-and-where-they-come-from) with [the call and the questions before a session](research-plan/recruiting.md); [section 5](#5-consent-and-what-is-kept) with [the consent sheet](research-plan/consent-sheet.md). |

Since the issue was written, ten other documents have handed questions to it, each with the words "for #81". [Section 10](#10-questions-that-other-documents-handed-to-this-one) lists every one and says where it is asked, or why it is not asked in this round.

The plan follows the owner's decisions of 10 December 2026 ([section 7 of the UX direction](ux-direction.md#7-decisions-for-the-owner)). Three of them shape it. The browser is in English only at first (decision 7), so everyone who takes part reads English. There are two protection modes, User-friendly and Privacy first (decision 3), so the test asks whether they are found and understood. Support for screen readers does not gate the first release (decision 5), so the test with people who use one is a later round and not this one.

## 2. What is known today

**There are no users to learn from.** On 19 December 2026 the project's repository held 227 issues and 229 pull requests, and every one was opened by the project's own account. No person outside the project has reported a fault, asked a question or proposed a change. The browser sends nothing to its makers, by design, so there are no usage figures either, and there never will be. What the project knows about its users it has to ask them.

**What the browser is today narrows who can use it.** The newest release, 0.2.0 of 16 December 2026, is a zip for Windows on 64-bit Intel and AMD processors, and it is not signed, so Windows warns before it starts ([the page about the window](../shell.md#download-a-windows-build)). The window is in English. It has tabs, bookmarks, downloads, settings and a button that shows what a site may do. It has no search: the address field takes addresses, and refuses words. It blocks nothing unless it is started with blocking lists, and none are published with it. Its welcome page says that some sites will not work yet. A person can try it. Nobody can yet use it as their only browser.

**Two published studies describe people who use privacy tools in browsers.** Neither is about this browser, both asked people in the United States, and both rest on what people said about themselves.

- Mathur and others asked users of blocking extensions why they had installed them. They report that "most Ad blocker users adopt these extensions primarily to improve their UX on the web and not to block" tracking, and that this held for most users of content blockers as well; users of tracker blockers did install them against tracking.[13] So a person who uses a blocker did not necessarily choose it for privacy. This is why the first question before a session asks openly why the person uses their browser, and does not ask whether privacy was the reason ([section 4](#4-who-takes-part-and-where-they-come-from)).
- In the same study, "Only about two-fifths (180/480) of participants who took" the second survey had met a site that their extension broke. Of those 180, 91 said that "they never attempted to fix and access the website when" it broke, and went elsewhere; one is quoted as saying "It depends if I really want to access the content, but I usually just navigate away."[13] The browser's answer to a broken site is a panel with steps and a report page. Part 4 of the interview asks what people really did the last time, and task 7 of the test asks them to try the report page.
- Story and others, in the report of a study in which "we conducted a demographically-stratified survey of 500" people, write that some people who used an ad blocker thought it was not working because they still saw some advertising, and suggest that "In this case, displaying the number of ads" blocked might help.[14] Task 3 looks at exactly that: what a person makes of the browser's own account of what it blocked.
- The same study found people who seemed to assume that a site "can only determine their location if websites access it" through the browser's question, and did not know that a site can also guess a place from the address a request comes from.[14] Question 18 of the interview asks what a site knows after a refusal. It matters here more than elsewhere, because this browser, as it is set at first, tells a site only a place the person chose.
- Its authors recommend "testing the tool with" people who are not experts, because wrong ideas arise while a tool is used.[14] That is the reason the questions before a session ask for at least three people who do not work with computers or with other people's secrets.

**The four sketches are still guesses.** [Section 4.4 of the UX direction](ux-direction.md#44-who-it-is-for) names four kinds of person: one who switched once already for privacy, one who is careful by profession, one who lives on the keyboard, and one who uses a screen reader, a magnifier or a high-contrast mode. Nothing above confirms or refutes any of them.

## 3. Who the first users are: the guess, and what would change it

Until the interviews are done, this plan works with one guess. It is an assumption and is marked as one wherever it is used.

**The guess.** The first people to use this browser are those of the first sketch: a person who has already changed browser once because of privacy, or changed its settings or added a blocker for that reason. They use Windows, because that is the only system the browser is published for. They read English, because the browser is in English only. They put up with an unfinished program, because they have changed tools before.

The other three sketches describe people who may well come, and whom the plan invites to the interviews. They are not who the first test is built around, for these reasons:

| Sketch | Why the first test is not built around it | What the plan does instead |
| --- | --- | --- |
| Careful by profession | Such a person wants to see and control what leaves the computer. What they would check first, the browser's own requests, does not exist yet: this copy checks for no updates and fetches no lists. | Invited to the interviews, at least two of ten. Card A of the interview and task 5 of the test ask about what the browser sends. |
| Lives on the keyboard | The window is further along for this person than for the others: every command has a key, and the settings list the keys and let them be changed. A test built around them would be a test of that one page, which is none of the issue's five tasks. | Invited, at least two of ten. Part 7 of the interview asks what they do by keyboard. In the test the person uses pointer or keys as they like, and the notes say which. |
| Uses a screen reader, a magnifier or high contrast | The welcome page and the new tab page are not described to a screen reader yet ([the page about the window](../shell.md#the-new-tab-page-and-the-welcome-page)), so a test would only find that. | Invited to the interviews. A test with a screen reader is a later round ([section 9](#9-after-the-first-round)). |

**What the interviews have to show, and what each answer would change.** The summary box of the interview guide ends with a line that asks which sketch the person is nearest to, or none. After the interviews, the ten boxes are read side by side for these five things:

| Question | If so | If not |
| --- | --- | --- |
| Did people change browser for a reason they call privacy, tracking or data, in their own words? | The first sketch stands, and its "needs first" column is checked against what they said they brought along and missed. | The sketch is rewritten around the reason they did give. If it was mostly advertising that annoys, as the study above found for blockers,[13] the welcome page's first sentence matters more than its second. |
| Did they bring bookmarks along, and by a file? | Import by file is the right first step, and task 1 tests the right thing. | If they brought passwords or open tabs first, or nothing, the order of what the browser offers to bring in changes. |
| Do they look at what their browser says about protection? | The site button and the count on the new tab page are worth their room. | They are noise for these people, and the room goes to something they did name. |
| When a site broke, did they do anything but leave? | The broken-site panel has an audience. | The panel's first step has to be much nearer and shorter, or the report page will see little use. |
| Do some people fit none of the four sketches? | A fifth sketch is written from them. | The four stand, each with the number of people behind it. |

Ten people cannot say how many of each kind there are. They can say that a kind exists, what such a person did, and in which words. The four sketches are rewritten from that, with the number of people behind every line ([section 8](#8-from-notes-to-findings)).

## 4. Who takes part, and where they come from

**How many.** Eight to ten people for the interviews, as the issue asks. For interviews that explore a subject, the Nielsen Norman Group writes that "for many exploratory-research studies, 5 participants are too few", cites a study in which "after analyzing 12 transcripts, the codes created remained complete and stable", and advises to "start small and analyze as you go, so you can stop once you’re no longer learning anything new".[4] So the summary boxes are read after every third interview, and the interviews stop at ten, or after eight if the last two brought nothing new.

Five of those people also do the usability test. Jakob Nielsen's advice for tests of this kind is that "The best results come from testing no more than 5 users and running as many small tests as you can afford."[1] He adds a condition that matters here: "You need to test additional users when a website has several highly distinct groups of users."[1] The five are therefore taken from one group, the people of the guess in section 3, and the other groups get rounds of their own later. One more person, who is not counted, does a rehearsal first ([section 7.1](#71-the-build-and-the-computer)).

**Who.** A person is invited if they chose or changed a browser, its settings or a blocker for a reason they themselves call privacy, tracking, advertising or data, within about the last three years. They are 18 or older and read English on a screen without help. Among the ten there are at least six who use Windows, at least two who work with computers or with other people's secrets and at least three who do not, and at least two who mostly use the keyboard. [The six questions before a session](research-plan/recruiting.md#the-questions-before-a-session) decide this, and they are the only place where facts about a person are collected.

**Who does not.** Nobody who works on the browser, and nobody in their household. People who know the makers are kind to what the makers built: of such participants the Nielsen Norman Group writes that "Their feelings for these team members may influence their behavior during the study."[10] At most two of the ten are friends or family of the person who runs the sessions, for the same reason.

**Where they come from,** in this order. Each step is taken only if the one before it did not bring ten people.

1. **People known at one remove.** The owner and the person who runs the sessions each ask people they know to name someone who fits: a colleague's friend, a neighbour's daughter. This is the quickest way, and the people are nearby, which the test needs.
2. **Local groups.** A library, a university department, an adult-education class about computers, a users' group, a meeting about privacy or free software in the town where the sessions are held. The call is read out or pinned up there, with the organiser's leave.
3. **A public call on the internet.** A forum or a community where people talk about browsers and privacy. This is the widest way and the only one that reaches people the team does not know. It also speaks for the project in public, so where it is posted is for the owner to say ([section 11](#11-for-the-owner)). The rules of the place are read first; many forbid such calls.

[The call](research-plan/recruiting.md#the-call) is written out, with blanks for a name and an address.

**Where the sessions are held.** An interview can be held in person, by telephone or by video call. The test is held in person only, on the computer of the person who runs it. Nobody is asked to install the browser on their own computer for the test: it is unsigned and unfinished, and what it leaves behind there would be the project's doing.

**A thank-you gift** is usual for an hour and a half of a stranger's time. Whether there is one, and what it costs, is for the owner ([section 11](#11-for-the-owner)). If there is one, the person gets it at the start and keeps it however the session goes. The plan works without one for people found by the first two ways.

## 5. Consent, and what is kept

**Consent is recorded on paper.** Before anything else the person reads [the consent sheet](research-plan/consent-sheet.md), or has it read to them, asks what they like, and signs it. The person who runs the session signs too. There are two copies, and the person takes one home: "you should always give the participant a copy of the signed consent form, so they can refer to it after the study".[11] The sheet says what the session is, what is written down, where the name is kept, what becomes public and how to withdraw. That is what consent means here: "The researcher informs the participant about what involvement in the study entails and the potential consequences of participating."[11]

**It has two boxes,** so that a person can agree to take part without agreeing to be quoted. The same source advises to "consider a modular consent structure, allowing participants to consent to certain parts or aspects of the study but not others".[11] The second box is never needed for taking part.

**For an interview at a distance,** the sheet is sent by e-mail and the person's reply is the record. It is printed and kept with the signed sheets.

**Nothing is recorded but notes on paper.** There is no sound recording, no film, no photograph and no recording of the screen. There are three reasons. It needs no tools: "No special equipment is needed; you simply sit next to a user and take notes as he or she talks."[2] It leaves less to keep safe: a voice and a face point to a person, and a sheet of notes with a number does not. And people who chose a browser for privacy are asked to trust a project they do not know; the plan assumes, without evidence, that more of them say yes when nothing is recorded. The price is that what was not written down is lost. A second person who only takes notes helps, where the participant agrees.

**What is kept, where, and for how long.**

| What | Holds | Kept | Until |
| --- | --- | --- | --- |
| Notes of the interview and of the test | A number (P1 to P10), what was said and done. No name, no employer and no town of the person's own. The town typed in task 4 is the one on the card, the town the session is held in; where a person types a place of their own instead, the form takes only what kind of place it was. | On paper, in an envelope, by the person who ran the sessions | The findings of the round after this one are published, so that the two rounds can be compared; then destroyed |
| The list of numbers | Name, how to reach the person, their number, how they heard of the study, the days of their sessions, and three answers from before the session in a word each: the system, work with computers or secrets (yes or no), keyboard or pointer | On one sheet of paper, in a second envelope | The findings are written up, and at the latest three months after the last session; then destroyed |
| The signed consent sheets | Name, signature, the two boxes | In a third envelope | As the legal counsel says in the paragraph that is still to be written |
| Messages and calls of people who answered a call or arranged a session; the reply by which a person agreed to an interview at a distance is one of them | Name, address or telephone number, and whatever they wrote, their answers to the six questions before a session among it | In the mailbox and on the telephone of the person who ran the sessions, and in a program for video calls if one was used | Of people who were invited: as the list of numbers, and deleted on the same day. Of people who were not invited: the round is over; then deleted |
| The profile folders of the test computer | The addresses the person opened, and the bookmarks of the test | On the test computer | The round is over; then deleted with the browser |

The name of a person who was invited is therefore in three places: on the signed sheet, on the list of numbers, and in those messages and calls. [The consent sheet](research-plan/consent-sheet.md) says so, and says when the last two end; how long the signed sheet is kept belongs to the paragraph that is still missing. The person who ran the sessions can delete only their own copies; the companies that carry e-mail and calls may keep records of their own, and the sheet says that too.

None of it goes into the repository, into an issue, into a chat or to an assistant on the internet, and neither does a photograph of it. The repository is public and keeps every earlier version of every file, so a name that got in could not be taken out again.

**What is never written down.** A reason for caring about privacy that is personal to the participant: an illness, a belief, a past danger, a dispute. The interview does not ask for one. If the person tells one, it is listened to and not noted.

**What becomes public** is in the findings ([section 8](#8-from-notes-to-findings)): what people did and said, with numbers and without anything that points to one person. A sentence is quoted only if its speaker ticked the second box.

**What is still missing.** One paragraph of the sheet is a placeholder in capitals. It has to say who is responsible for the notes and the sheets, on what ground they are kept, for how long the signed sheet is kept, what rights the person has and where they can complain. That is legal text, and this plan contains none. The legal counsel writes it with the owner ([section 11](#11-for-the-owner)), and until then no session is held. The plan was written so that as little as possible depends on that paragraph: no recording, no names on notes, no personal reason for caring about privacy asked or noted, and an early end for the one list that joins names to numbers. One question does touch something sensitive, and whoever writes the paragraph should know it: whether a person uses a screen reader, a magnifier or the like, which can say something about their health. It is asked before a session: an answer given in writing stands in a message beside the name until the message is deleted, and the list takes only "keyboard" or "pointer" from it. It is asked again in the interview, where the answer stands on notes that carry a number.

## 6. The interviews

[The interview guide](research-plan/interview-guide.md) has an opening to read out, 26 questions in eight parts, two cards and a summary box. It takes 30 to 40 minutes.

**It asks about what happened, not about what would be liked.** Nielsen's warning about interviews is that "The critical failing of user interviews is that you're asking people to either" remember past use or guess at future use, and his advice is to "Ask users to recall specific instances in which they faced a particularly difficult case or when something worked particularly well."[9] Every part of the guide therefore starts from one event: the last time the person changed browser, the last time a site did not work, the last time a site asked where they are. The guide forbids one question by name, whether the person would use this browser, because "you can't ask "Would you use (potential future) feature X?" because users can't predict something they haven't seen".[9]

**What each part is for.**

| Part | Asks about | Serves |
| --- | --- | --- |
| 1. The browsers in use | Which browser, on which system | Which sketch; whether the person can do the test |
| 2. The change | The last change of browser or of its settings: why, what was brought along, what was missed | The first sketch's "needs first"; task 1 |
| 3. What the browser should stop, and how they know | What they expect, and whether they look at what the browser shows | Task 3; the site button; the count on the new tab page |
| 4. When a site does not work | What they did the last time | The broken-site panel and the report page; task 7 |
| 5. Sites that ask for something | The last request for a location, and what a site knows after a refusal | Task 4; the specification of the location |
| 6. What the browser itself sends | Updates, reports after a crash, what they believe is sent | The sentence of the welcome page; task 5; the second sketch |
| 7. Keys and tools | Keyboard use and assistive tools | The third and fourth sketch |
| 8. A browser they did not know | What made them keep or drop one | What a first hour with this browser has to get right |

**The two cards come last,** so that nothing of this browser colours the answers before them. They show wording that cannot be tested in the window yet: the sentence about what the browser sends, with the note about the daily check on the back, and the choice of the two modes from the first-run screen, which is not built. Card B is printed in two orders, and [section 10](#10-questions-that-other-documents-handed-to-this-one) says what that can and cannot show.

**A person who does both** has the interview first and the test second, with a break between them. Together they take about an hour and a half. That is the upper end of what is usual: "The typical user test is 60–90 minutes. After that, users get tired".[8] If the person looks tired after the interview, the test is held on another day.

## 7. The usability test

One person at a time sits at the test computer, reads a task from a card, does it, and says aloud what they are thinking. The person who runs the session watches, takes notes and stays quiet. Nielsen wrote of it that "Thinking aloud may be the single most valuable usability engineering method", and its rule for the one who runs it is short: "Shut up and let the users do the talking."[2] The method has a known weak point, which the script is built around: "Prompts and clarifying questions are usually necessary, but from an untrained facilitator, such interruptions can very easily change user behavior."[2] So the script writes out every word the facilitator says: the opening, each hint, and each question after a task.

When the person asks a question, the facilitator gives it back. In the words of the Nielsen Norman Group, "The facilitator does not answer the user’s question; rather, they bounce the user's question back to them", for example with "What would you do if you were really doing this on your own?"[7] The script has those lines too.

### 7.1 The build and the computer

**The build has to be newer than release 0.2.0.** That release has no question for the location, no history and no search in a page; its own notes say so. Task 4, which the issue names, cannot be done in it. All of that has been merged since, and the walk of section 7.4 was done on the development branch of 19 December 2026. No release holds it yet. There are two ways to a build that does. The Windows check makes a test download of every change that is merged, and [the page about the window](../shell.md#download-a-windows-build) says how to get it; it is a debug build, which is slow, it needs an account with GitHub, and it is deleted after 30 days. Or a pre-release is made for the test, which is a release build and stays. The second is better for a test in which waiting is noted; it is a step the project takes in public, and [section 12](#12-proposed-follow-ups) proposes it.

**The computer runs Windows,** because the browser is published for nothing else. [The kit's page](research-plan/kit/README.md) says how to set it up in six steps, with nothing to install: the zip, a file of nine made-up bookmarks, and a start file that opens the browser on the welcome page with a new, empty profile for each person.

**The start file has not been run on Windows.** The people who wrote this plan have no Windows computer. The kit's page says so, makes the first try a step of the set-up, and gives the line to type by hand if the file fails.

**The browser blocks nothing in the test.** It needs lists of what to block, and none are published. It says so itself, at the top of its settings and in the site button's panel. The welcome page of such a build says so too (W3, mended): "This browser does not block ads and trackers yet." Task 3 is written for this build, and the script has the facilitator ask the person afterwards what they made of the panel's "Blocking is turned off for all sites".

**The tasks use four sites that belong to other people:** Wikipedia, OpenStreetMap, a page made for trying out what a site may ask of a browser, and a page made to fail. They can change or be unreachable. The script has them checked the day before.

**A rehearsal comes first.** The whole session is run once with a person who is not counted. This is what the Nielsen Norman Group calls a pilot test, in which the person who will run the study "runs through a session or two in advance of the main, scheduled study".[5] The walk by machine of section 7.4 does not replace it. A script finds out whether a task can be done. Only a person finds out whether a card is understood.

### 7.2 The tasks and what is measured

The issue names five tasks. They are tasks 1 to 5 here, in the order in which a person who has just got the browser would meet them. Tasks 6 and 7 are added because other documents asked for them; task 7 is done only if time is left.

The cards say what the person wants and not what to press, because "Task scenarios that include terms used in the interface also bias the users."[6] They give what is needed to do the task, such as the name of the file and of the town, as the same source asks: "Provide the participant with all the information that she needs to complete a task, without telling her where to click."[6] Two cards do carry words of the interface, and the task cards' page says which and why.

| # | Task, in the issue's words | The card asks the person to | Done when | Also noted |
| --- | --- | --- | --- | --- |
| 1 | Bring bookmarks in | Get the bookmarks of a file on the desktop into the browser, and open one of them | The bookmarks page lists the nine bookmarks, and Wikipedia was opened from them | Whether the box on the welcome page was ticked; what was typed for the file |
| 2 | Open a site | Open the map site as well, without closing Wikipedia, and go between the two | Both are open in tabs, and the person went from one to the other and back | Every text typed into the address field; how the second tab was opened |
| 3 | Find out what was blocked | Find out what the browser stopped on the page | Today: the person opened the site button's panel and says that nothing is blocked. With a build that blocks: the person says how many requests were blocked and names one | What the person takes the site button's picture to mean, asked before the card |
| 4 | Let a site use the location once | Get "the weather where you are" from a page that asks for the location, without letting it ask again | The page's button is green, the place is the town the person meant, and the answer was "Allow this time" | The time from the question to the green button; which answer was pressed first; whether the label "No place chosen" was seen |
| 5 | Find a setting | 5a: find out whether the browser gets in touch with its makers unasked. 5b: set the other protection mode | 5a: the person reached the switch for updates, or the one for the blocking lists, and says it is off. 5b: "Privacy first" is ticked | Where the person looked for the settings; the words typed into the settings' search field |
| 6 | (added) | Use the same page a week later, from another town | The person changed the place before the site was told, or straight after | Whether the old town was noticed alone, after a question, or not |
| 7 | (added, if time is left) | Go as far towards telling the makers about a page that fails as can be done | The person reached the report page and can say that nothing was sent | Which button of the failure page was pressed first |

**The measure is one of four marks** for each task and person, ringed on the notes form:

| Mark | Means | Counts as |
| --- | --- | --- |
| A | Done alone, without a wrong turn that cost more than a moment | Done |
| B | Done alone, after a wrong turn or with clear doubt | Done, and the wrong turn is a finding |
| C | Done after a hint | Not done alone |
| D | Not done: stopped, gave up, ran out of hints, or thought it was done when it was not | Not done |

A hint is given only after two minutes without progress, in words that the script fixes, so that C means the same for every person. "Thought done" is written beside a D when the person believed they had finished: at home nobody would have told them.

**The marks are reported as counts,** in the form of 3 of 5 done alone, and never as percentages. Five people cannot carry a percentage: "Although small tests give you ample insight into how to improve design, such tests do not generate the sufficiently tight confidence intervals that traditional metrics require."[3]

**What the counts are used for.** This is a judgement of this plan, not a finding: a task that two or more of the five did not do alone (C or D) has a problem that is rated at least major in section 8, and a task that anyone left believing it was done when it was not has one as well. A task that all five did alone can still hold problems; the wrong turns of mark B are where they are found.

**One time is taken,** in task 4, from the moment the question appears to the moment the page's button turns green, because [the specification of the location](location.md#10-implementation-issues-to-file) asked how long the way to the settings and back takes. It is written to the half minute and reported as a range. It says little: a person who thinks aloud is slower, and "the extra time it takes for users to verbalize their thoughts contaminates task time measures".[3] No other time is taken.

**There is no questionnaire and no rating by the person.** The session closes with four open questions instead. With five people a mean of ratings says nothing, and Nielsen's view of them is that "Subjective ratings are weak data in the first place."[8]

### 7.3 What this round cannot show

| Not shown | Why | When it can be |
| --- | --- | --- |
| Whether people can find out how much was blocked, and where | The build blocks nothing without lists, and none are published. Task 3 tests only whether the browser's "nothing is blocked" is found and understood. | When a build with lists exists. Task 3 already has its second "done when". |
| Whether the choice of the two modes is understood on the first-run screen | The screen is not built. Card B of the interview shows its words on paper, which tests the words and not the screen. | When the screen is built. |
| Anything about updates: the lines in About, a newer version on a metered connection | The updater is not built. The switch is there and off, and the page says "This copy does not check for updates." | When the updater is built. |
| Anything about reports after a crash | Not built. | When built. |
| Use with a screen reader or a magnifier | The window's own pages are not all described to a screen reader yet. | A round of its own ([section 9](#9-after-the-first-round)). |
| How well searching from the address field works | There is no search. A person who types words is told so, and the script notes whether they see the message. | When a search engine is wired in. |
| How many people of each kind there are | Ten interviews and five tests show that a thing happens, not how often it happens among all users. | Never from this method. The project keeps no usage figures. |

### 7.4 What a walk through the window showed

Before the cards and the script were written, the tasks were done in the built window by a script: [`walk.py`](research-plan/pilot/walk.py) starts the browser in a virtual display on Linux, moves the pointer, clicks and types as [`round-1.txt`](research-plan/pilot/round-1.txt) tells it, and writes down the title of the window after every step. [The folder's page](research-plan/pilot/README.md) says how to run it again and has the record of the run, with eight pictures. It was done on the development branch on 19 December 2026, in a debug build: first at commit `5f42eca16e`, and again at `5a52e5988c` after a change to the location had been merged that day. The record is that of the second commit.

**All seven tasks can be done.** Each "done when" of section 7.2 was reached in the window by pointer and keys alone, except that of task 3 for a build that blocks. It took two runs. The first went wrong in two places: the tabs changed places under the clicks, which is W10 below, and one step of the script itself was wrong. The record of the first run is kept beside that of the second.

**Ten things were seen on the way** that are likely to stop or mislead a person. They are what one member of the team saw while writing the script. No participant has met them, and the ratings are that one person's. They are listed so that the person who runs the sessions knows where to look, and [section 12](#12-proposed-follow-ups) proposes what to do about them.

| # | What was seen | Where | Whom it is likely to affect | Rating | Recommendation |
| --- | --- | --- | --- | --- | --- |
| W1 | Nothing on the screen leads to the settings, the bookmarks or the history. The window has no menu and no button for them; they open by a key (Ctrl+comma, Ctrl+Shift+O, Ctrl+H) or by an address typed by hand. | Tasks 1 and 5 | Everyone who does not know the keys | Major | A visible way to the three pages. **Mended in issue #472:** the toolbar has three buttons at its right end, after the downloads button and on every page, the three pages included: "Bookmarks", "History" and "Settings". Each is the button of the command whose key opened the page, takes its place in the order of Tab, and is in the window's tree. They stand where the menu of [the UX direction](ux-direction.md#32-the-window-tabs-address-bar-toolbar-menus) will be; until it is built, a button with its name on it is found where an icon would not be. In a window narrower than 1000 logical pixels the three stand in a row of their own under the toolbar, at the right, so that the address field keeps its width (about 345 px at 680, about 265 at 600) and no button is cut off; [`narrow.txt`](research-plan/pilot/narrow.txt) is the record. The width counts in the window's logical pixels, so a larger text size (settings, Appearance) counts too: at 150% a window of 1100 pixels is 733 wide and has the second row, and at 100% again it has one; [`text-size.txt`](research-plan/pilot/text-size.txt) is the record. The hints of tasks 1 and 5 now say where to look and no longer give a key; [`round-1.txt`](research-plan/pilot/round-1.txt) opens the settings, and leaves and enters them again, by pointer alone, and [the walk's page](research-plan/pilot/README.md) has the record. |
| W2 | To bring bookmarks in, the person has to type where the file is. The form says "Type where the file is" and has no button that opens the system's file window. | Task 1 | Everyone who does not know how a path is written | Major | A button that opens the system's file window. **Mended in issue #472:** the form of import has a button "Choose a file" between the field and "Import file". It opens the system's file window over the browser window, and the file that is chosen there is put in the field, with the keyboard on "Import file"; closing the window changes nothing, and typing the place still works ([rule BK13](ux/bookmarks.md#2-what-we-do-and-why)). The page's part is tested (`tests/bookmarks_page.rs`: the button's place in the order of Tab, one request for the window, the place in the field, nothing changed when none is chosen); the system's window itself is not driven by any test, on either system: on the machine of the walk (Linux, no desktop portal) the click leaves the form as it was, which [`round-1.txt`](research-plan/pilot/round-1.txt) shows, and whether the window opens on a desktop and on Windows has not been seen by anyone yet. Hint 1 of task 1 now points at the buttons under the field, and the slip is hint 3, for a person who has the window open and cannot find the file. |
| W3 | The welcome page says "This browser blocks ads and trackers." The build blocks nothing, and says so in two other places: "Blocking is turned off for all sites." in the panel, and a line at the top of the settings. | First look, task 3 | Everyone; it bears on whether the browser is believed | Major | The welcome page of a build without lists says what is true of that build. **Mended in issue #472:** the first sentence of the welcome page is "This browser blocks ads and trackers." only where the blocker was started from a lists file and blocking is on for all sites; in a build without lists, with blocking switched off, or whose blocker could not start, it is "This browser does not block ads and trackers yet." (`start_page::blocking_sentence`, tested; the choice is made from the state the site button already reads, `SiteState::blocks_anything`, tested). [`round-1.txt`](research-plan/pilot/round-1.txt) starts a build without lists, and its picture `00-welcome` shows the new sentence. The facilitator no longer has to put the page right: the line after task 3 of the script and the note under "The browser blocks nothing in the test" are changed to match. |
| W4 | A site whose certificate has run out did not get the same page every time. Asked for by its name alone, it got the warning about the certificate in three walks ("This browser could not check that this is really expired.badssl.com"), and in three others a page headed "expired.badssl.com could not be reached with encryption", which says that the site "may have no encryption" and offers a button that opens it without. Asked for with `https://` in front, it got "This page could not be loaded" and "This browser could not tell why." in two walks. **The cause was found in issue #472: it is the site's, and not the window's.** The site, or something on the way to it, resets about one secure connection in three while the encryption is being set up, before the certificate has arrived. `curl` is reset in the same way with no browser at all: [`site-resets.sh`](research-plan/pilot/site-resets.sh) counts it, and its [record](research-plan/pilot/results/w4-resets.log) has 8 to 11 of 30 connections to `expired.badssl.com` reset on two computers, and none of 30 to `example.org`; the other names of the same site do it too, and `curl --tls-max 1.2` was never reset (30 of 30), so it depends on how the client says hello. The page follows the **first** request of the load, the document. When that meets the certificate, the engine says so and the window shows the warning (rules NH6 and NH1 of [the broken-site specification](ux/broken-site.md)). When it is reset, the engine gives one error with the library's text, "Connection reset by peer", and no kind (`broken/failure.rs`, `kind_from_engine`), and the window shows, for a name typed alone, the page that asks (NH7), and for `https://` the page "could not tell why". A development build that printed what each request met agreed with the page in 8 of 8 walks; the request for the site's icon that follows has an outcome of its own and decides nothing. Taking the post-quantum key share out of the browser's hello did not stop the resets (3 of 10 loads were still reset), so which part of the hello the site dislikes is not known. | Task 7 | Anyone who meets such a site. The second page says something untrue of this site and invites a less safe step than the warning does. | Major | **Not mended in issue #472, because it is not the window's fault; mended in the engine in issue #506:** a secure connection that is reset or closed during the handshake is now tried once more, at once, on a new connection ([rule NP9](ux/broken-site.md#51-the-rules)), so the walk's `expired.badssl.com` gets the certificate warning unless both tries are reset, which at the measured rate of one in three would be about one load in nine (an estimate that takes the two tries to be independent; it was not measured in the browser). Then the page says that the connection was cut off while encryption was being set up, and no longer that the site "may have no encryption". The description above is of the browser before that change. On Windows neither the cause nor the cure was tried with this site; the handshake is done by the same library. |
| W5 | Words typed into the address field are refused, and the message, which begins "That is not an address." and ends "There is no search yet.", appears at the lower left corner of the window, far from the field. | Task 2 | People who search from the address field, which is most people (an assumption) | Major while there is no search | The message at the field. It goes away with a search engine. **Mended in issue #472:** the message of a refused address stands under the address field, where the person is looking, and not at the lower left corner. Every other message of the window (a list copied, a place that could not be kept) still stands in the corner. The tab keeps the words of the refusal apart from its other notice (`Tab::refuse_address`, `notice_is_refusal`, tested), so a message that something else puts after it is not drawn at the field; where the message is drawn is in `app/view.rs` and is shown by the walk [`words.txt`](research-plan/pilot/words.txt) and its picture `results/words-refused.png`. It goes away with a search engine. |
| W6 | The label "No place chosen" opens the settings at the top of "Privacy and protection". The row for the place is at the end of that page, and in a window 800 pixels high it is out of sight. The keyboard is on the row's button, so Enter opens its form; a person with the pointer sees a page that says nothing about a place, and has to scroll. When the form is open, the list of towns appears at the window's lower edge. | Task 4 | Everyone who follows the label with the pointer, in a window of that height or less | Major | Bring the row into view when the label opens the page, and the list when it appears. **Mended in issue #472:** the page that the label opens (and the panel's "Choose a place") is scrolled to the row for the place, which is brought into view whole, with its button; when the form opens and the list of towns appears, the row, the form and the towns are brought into view together. The window measures where the row and the part that scrolls are (`app/reveal.rs`) and `scroll.rs` says how far to scroll (tested); which items are the row, with its form and its towns, is `place_group` (tested). If the settings are already open in another tab, the label brings that tab forward and opens the page at the place; before, it left the page as it was. Shown by `round-1.txt` task 4 (`results/04-settings-at-place.png`, `results/04-town-typed.png`), whose steps now press the button of the row and the town with the pointer, and by [`place-other-tab.txt`](research-plan/pilot/place-other-tab.txt). |
| W7 | After "Allow this time" with no place chosen, the page is told that the location is not known and shows a failure. A second click on the page's button asks nothing more, because the answer still holds. The way on is the label "No place chosen" beside the address field. | Task 4 | Everyone on the first use of a location | Not rated: this is the cost that [the specification](location.md#56-what-it-costs) accepted, and task 4 measures it | None before the test. |
| W8 | About shows "Version 0.1.0". The release is called 0.2.0. | Notes form | Anyone who reports a fault and names the version | Minor | One number. Seen in a development build; the number is that of the package's own file. **Mended in issue #472:** the cause was that nobody changes the number when a release is cut: the window shows the `version` of `preck/shell/Cargo.toml`, which stayed 0.1.0 through the release of 0.2.0, so the published 0.2.0 says 0.1.0 as well (a copy that people already have keeps saying it; nothing mends that). It is 0.2.0 now, in `Cargo.toml`, in the line of `Cargo.lock` and in the line `preck-shell 0.2.0` of the page of licences (`etc/ci/licence_pages.py check` reads the last two against the code); a development build after 0.2.0 says 0.2.0 until the pull request of the next release raises it, and [CONTRIBUTING.md](../../CONTRIBUTING.md#branches-and-releases) now says that this pull request does it. [`small.txt`](research-plan/pilot/small.txt) shows About with "Version 0.2.0" (`results/small-about.png`). |
| W9 | Small things: a long page title runs under the tab's close button; the hint of the new-tab button covers the bookmark star; a stray white tick is drawn at the lower edge of the settings; after the mode is switched, the two sentences that confirm it stand twice on the page; some of Wikipedia's icons are drawn as black squares. | Everywhere | Nobody is stopped | Minor | One ticket for all five. **Three mended, two kept, in issue #472** ([`small.txt`](research-plan/pilot/small.txt) and its pictures in `results/`): **(1) The title** is cut at the edge of its own room, in a box of its own, and does not run under the button that closes the tab (`tab_view.rs`; `small-long-title`). **(2) The hint** of the new-tab button stands to the left of the button, over the row of tabs. Below the button it covered what lies under the right end of the toolbar: the star at the time of the walk and, since W1, "History" and "Settings" (`small-new-tab-hint`). **(3) The two sentences** ("Privacy first is on. …" and "Pages that are open follow the new mode fully after they are reloaded.") stood twice, once at the top of the page, as the lines said without moving the keyboard (rule ED5), and once under the row of the mode (rule EP3). They stand once now, as a status under the row; the model of the page leaves out of the top those lines that a shown row has under it (`settings/describe.rs`, tested: `the_two_lines_after_a_switch_of_the_mode_are_said_once`; `small-mode-switched`). **(4) The tick: not mended.** It is the tick of the box "Keep a list of the pages I visit", drawn below the area that scrolls when that row lies across its lower edge, as it does when Privacy and protection is first opened at 800 pixels high; the box itself is cut there, the tick is not, and the pixels stay on the screen when another page is opened (`small-about` is taken before the page of privacy is opened; every picture of that page in `results/` shows it near x=351, y=765). The cause was found by reading Iced 0.14's software renderer (`iced_tiny_skia`, `engine.rs`): a check box draws its tick as text through `fill_text`, and for that kind of text the renderer decides whether to clip by comparing the viewport with the clip, and not the glyph's own bounds, so the clip is never applied. It is a fault of the toolkit; mending it here would mean either a copy of the check box or a patched Iced, which a small fault that stops nobody does not justify. It is issue #500. **(5) The black squares: not mended, and not the window's.** Wikipedia's toolbar icons are an empty box with a background colour and `mask-image: url(…)`, which gives them their shape; the engine does not paint a mask image yet (`components/layout/style_ext.rs` has "TODO: Support `mask-image`"), so the box is drawn whole. `small-mask` is the same with a circle: a red square. It needs work in the engine's layout and display list, and is issue #501. **Mended there since:** the engine paints `mask-image` now, and the page of `small-mask` draws a red circle (the picture in `results/` is from before). |
| W10 | A click on the first tab and then a click on the second did not bring the second tab to the front. The first tab moved to the second place and stayed in front, as if it had been dragged there. A third click, on the first place, then showed the other page. Seen in every one of four walks, on both commits, with a scripted pointer that presses and lets go within a hundredth of a second and then jumps to the next place. Whether a hand does the same is not known. | Task 2 | If a hand does the same: everyone who goes from tab to tab with the pointer | Critical if a hand does the same; otherwise nothing | For the developers to try by hand first; [`tabs.txt`](research-plan/pilot/tabs.txt) has the clicks, and its record shows the titles. The script notes whether the tabs change places. **Mended in issue #471, after this walk:** the window listened for the release of the button only once a tab was held, so a release within a few thousandths of a second of the press was not heard, and the tab was carried along by the next move of the pointer. The release is now heard at all times, and [`results/tabs.log`](research-plan/pilot/results/tabs.log) shows the four titles that were expected (the record before is `tabs-before-fix.log`). A hand on Linux or on Windows has not been tried. |

**Three choices follow from the walk.**

- **The map site is not used for the location.** OpenStreetMap opens well in the browser, and its own button brings the browser's question. But after the place was chosen and the answer given, the map did not move in twenty seconds, in three tries. So task 4 uses the plain test page, whose button turns green or red, and the map site is only the second tab of task 2.
- **Nobody is asked to try W10 by hand in a session.** It should be tried by a developer before the first session; a person who cannot go from one tab to another would lose task 2 to a fault that is already known.
- **The hints for W1 and W2 were in the script from the start.** Without them, tasks 1 and 5 would most likely end at the first step for most people, and nothing behind that step would be seen. W1 and W2 are mended (issue #472), and their hints now say where to look; the slip of task 1 is the last hint (hint 3). If they are mended before the round, the hints stay unused and cost nothing.

## 8. From notes to findings

**On the day,** within fifteen minutes of each session and before the next person comes, the person who ran it fills in the box at the end of the form: the three things that went worst, each as what the person did, what the browser showed, and what the person said.

**After the last session,** two tables are made.

1. **People by tasks:** a row for each person, a column for each task, the mark in each cell. It is the whole of the numbers.
2. **Problems:** a row for each thing that stopped, slowed or misled someone. A problem is written as what was seen, never as its cure: "three of five typed words into the address field and did not see the message", not "the message is in the wrong place".

**Each problem is rated** critical, major or minor, the three words the project uses elsewhere. Nielsen names what a rating rests on: "The frequency with which the problem occurs: Is it common or rare?", then its impact, whether people can get past it, and its persistence, whether it bothers them once or every time.[12] Here:

| Rating | Means |
| --- | --- |
| Critical | A person could not do the task at all, or believed it done when it was not, or was led to a step that harms them (told a site a place they did not mean; opened a page without encryption and did not know). |
| Major | A person needed a hint, or took a wrong turn that cost minutes, or two or more of five were slowed in the same place. |
| Minor | A person was slowed for a moment, or remarked on it, and went on. |

**Two people rate, apart, and then compare.** One of them is the person who ran the sessions. Nielsen's own finding is that "My experience indicates that severity ratings from a single evaluator are too unreliable to be trusted."[12] Where the two differ, both ratings are published.

**The findings are a document in this folder,** `research-findings-round-1.md`, written like this one. For each problem it gives what was seen, in which task, how many of the five met it, the rating, and a recommendation; then the interviews, as answers to the five questions of section 3. It contains no name, employer, town or date of a session, and no sentence of a person who did not tick the second box. Before it is committed, the person who ran the sessions reads it once only for that.

**Then three things happen.** An issue is filed for each problem rated critical or major, and one for the minor ones together. Section 4.4 of the UX direction is rewritten from the interviews: each sketch kept, changed or dropped, with the number of people behind it. And the questions of section 10 get their answers, each in the document that asked.

## 9. After the first round

Nielsen's argument for five people is an argument for more than one round: "After the first study with five participants has found 85% of the usability problems, you will want to fix these problems in a redesign", and then test again.[1] The figure is from his own studies of other products; nothing says it holds here. What it does support is the order.

| Round | When | With whom | What |
| --- | --- | --- | --- |
| 2 | After the critical and major problems of round 1 are mended | Five new people of the same kind | The same seven tasks, so that the marks can be compared |
| With lists | When a build blocks | The people of round 2, or five new | Task 3 with its second "done when"; the count on the new tab page |
| First run | When the first-run screen is built | Five new people, who have not seen card B | The screen itself: the notice, the terms, the two modes |
| Screen reader | When the window's own pages are described to one | Three to five people who use one every day, on Windows | The same tasks by keyboard and speech, together with [the test by hand of the route for screen readers](accessibility-route.md#8-what-a-person-has-to-try-by-hand) |
| Other systems | When there is a build for one | People who use that system | The same tasks |

The interviews are not repeated. Their summary boxes are kept until round 2 is written up, so that a later reader of the notes can check the rewritten sketches against them.

Nielsen's article has one more sentence that this project should keep in view: "The most striking truth of the curve is that zero users give zero insights."[1] Today the number is zero.

## 10. Questions that other documents handed to this one

Each row is a sentence in another document that names #81. "Interview" and "Test" say where it is asked in this round. "Later" names the round of section 9 that can ask it. "Not by this method" means that a handful of people watched once cannot answer it.

| From | Question | Where it is asked |
| --- | --- | --- |
| [Own requests](own-requests.md#113-the-sentence-on-the-screen), follow-ups 4 and 13 | What people take "sends nothing about you" to mean, and whether a daily check for updates is within it | Interview, card A (A1, A2). Test, first look, question 2. |
| Own requests, follow-up 13 | Whether they find the two switches | Test, task 5a. |
| Own requests, [section 10.3](own-requests.md#103-the-words) and follow-up 13 | Whether "the internet address" is understood | Interview, card A (A3). Test, after task 5a. |
| Own requests, follow-up 23 | What a copy with both checks off does for a person who never answers the question | Test, after task 5a: "what does that mean for you in half a year?" This asks for an opinion, which is weak evidence; what people do can be seen only once there is an updater. |
| [First run](first-run.md#17-proposed-follow-ups), follow-up 10 | Whether people can say what will be different tomorrow in each mode | Interview, card B (B2). Test, after task 5b, for the mode they switched to. |
| First run, follow-up 10 and rule FM3 | Whether the mode that stands first is chosen more often for that reason | Interview, card B, in two printings. **Not by this method:** with five people for each printing, only a difference of nearly all against nearly none would mean anything. The notes record the choice; a real answer needs hundreds of people, and the project has no way to count them. |
| First run, follow-up 10 | Whether "a site shown inside another site" is understood | Interview, card B (B3). |
| First run, follow-up 10 | Whether people believe the sentence about quitting | Interview, card B (B4). |
| First run, follow-up 10 | Whether they find the mode again in the settings | Test, task 5b. |
| [Location](location.md#10-implementation-issues-to-file), item 9 | Whether people get from the question to the settings and back, and how long it takes | Test, task 4: the mark and the one time. |
| Location, item 9 | Whether they expected the computer to find the place by itself | Test, after task 4. Interview, question 18. |
| Location, item 9 | Whether the line that shows the place is read; whether the label "No place chosen" is noticed | Test, tasks 4 and 6, on the notes form. |
| Location, item 9 | Whether a place that is no longer true is noticed, with "Always allow" and without | Test, task 6, without "Always allow". With it: only if a person chose "Always allow" in task 4, which the card steers away from. Later, round 2, with a card of its own. |
| Location, [section 6.1](location.md#61-with-the-usual-value) | Whether the way by the settings is too hard, so that the alternative has to be looked at again | Test, task 4. Two or more of five at C or D reopen it. |
| [Updater](updater.md), follow-up 13 | Whether the lines about updates are understood; what people do when a newer version waits on a metered connection | Later, when the updater is built. |
| [Address field](ux/address-field.md), follow-up 8 | The fixed order of suggestions against one ranked list; whether completion inside the field and a list on focus are missed | Test, task 2: what is typed and whether a suggestion is taken are noted. A profile of nine bookmarks and no history cannot compare two orders. Later, round 2, with a filled profile. |
| Address field, follow-up 8 | Rules A4 and A5 with a screen reader; D10 with a right-to-left script | Later, the round with a screen reader. D10: not planned; the browser is in English only. |
| [Broken site](ux/broken-site.md), follow-up 14 | Whether people understand that nothing is sent until they post; whether they find the way to the form and back | Test, task 7. Interview, question 16. |
| Broken site, follow-up 14 | Whether "Go back" is what they press on a warning; whether "More" is found; whether a list of sites always opened without encryption is missed; whether the line is read | Test, task 7, in part: the first button pressed on the certificate warning is noted. The rest: later, round 2. |
| [Crash reports](ux/crash-reports.md), follow-up 10 | Everything about the crash line and the report | Later, when built. Interview, question 22, asks what people did with such a question in another browser. |
| [Permission prompts](ux/permission-prompts.md), follow-up 10 | Whether a question that does not take the focus is noticed | Test, task 4: how long before it is noticed. |
| Permission prompts, follow-up 10 | Whether the page's own button or the row in the panel is found after a quiet refusal; whether "Block" is understood as lasting; whether "Allow this time" ending surprises | Test, after task 4: "what would the other two answers have done?" What people do after pressing "Block" is seen only if someone presses it. |
| Permission prompts, follow-up 10 | Whether the mark is noticed and "Stop" understood; whether a clock on "Allow this time" is missed; rule PK8 | Later, round 2, with a task for the camera or the microphone. |
| [Settings](ux/settings.md), follow-up 10 | Whether people use the search or the list; which words they type | Test, task 5a; the words go to the settings' list of other words for a setting. |
| Settings, follow-up 10 | Whether "Put back" and "Changed by you" are understood; whether the question on switching the mode is read | Test, task 5b, for the question. The other two: later, round 2. |
| [Site button](ux/site-button.md), follow-up 10 | Whether the shield is read as "the browser is blocking" or as "this site is safe"; whether the three shapes are told apart | Test, before task 3: one shape, on the screen. The three shapes side by side in grey, on paper: later, with lists. |
| Site button, follow-up 10 | Whether the line "Protection mode" in the panel is noticed; whether people expect the reload and lose work to it; whether "Show" is found; whether step 2 is understood | Test, task 3, for what is read aloud in the panel. The rest: later, with lists, because the panel's steps are about blocking and nothing is blocked. |
| Site button, follow-up 10 | Rules SA1 and SA4 with a screen reader | Later, the round with a screen reader. |

## 11. For the owner

The plan needs four things that only the owner can give. Each has a recommendation, and the plan goes ahead on it unless the owner says otherwise. No session can be held before the first and the fourth are done.

1. **A person to run the sessions.** The team that wrote this plan cannot sit beside anyone. It takes about three working days in all: half a day to set up and rehearse, ten interviews of 40 minutes, five tests of 50 minutes, and a day to write up. It can be the owner or someone the owner asks. *Recommended:* one person for all sessions, who did not build the window, and a second who only takes notes in the tests.
2. **Where a public call may be posted,** if the first two ways of section 4 do not bring ten people. A call in a public place is the project speaking in public, before it has said much else there. *Recommended:* not yet; start with people known at one remove and with local groups, and decide about a public call when it is seen how many are missing.
3. **Whether there is a thank-you gift, and what it may cost.** *Recommended:* none for people known at one remove; for strangers, a voucher of small value, the same for all, given at the start.
4. **The last paragraph of the consent sheet.** It is legal text, and the plan leaves a placeholder for it. *Recommended:* the team's legal counsel drafts it with what section 5 says is kept, and the owner approves it. Section 12 proposes the ticket.

One more thing is the owner's because it is public, and the plan only names it: a pre-release that holds what was merged since 0.2.0, for the test computer ([section 7.1](#71-the-build-and-the-computer)).

## 12. Proposed follow-ups

No issue has been filed. These are proposals, in the order in which they hold up the first session.

1. **Legal: the last paragraph of the consent sheet.** For the legal counsel. Done when the placeholder in [the consent sheet](research-plan/consent-sheet.md) is replaced and the sentence above it, that the sheet is not ready, is removed.
2. **A pre-release for the test.** A release build of the development branch, published as a pre-release, with the question for the location in it. Done when the kit's first step can name it. Until then the kit's first step falls back on the test download of the Windows check.
3. **The start file on Windows.** Someone with a Windows computer does step 4 of the kit's page and says what happened. Done when the sentence "has not been run on Windows" can be removed from the kit's page, or the file is mended.
4. **Clicks on tabs** (W10). A developer does the four clicks of `tabs.txt` by hand, on Windows and on Linux. Done when it is known whether a hand moves the tab; if it does, an issue for the cure exists and is mended before the first session. The scripted clicks are mended (issue #471); the hand on Windows and on Linux is still to be tried.
5. **A visible way to the settings, the bookmarks and the history** (W1). Done when each can be reached by pointer from any page, and the walk's steps for tasks 1 and 5 can be rewritten without keys. **Done in issue #472:** the three buttons at the right end of the toolbar, and the steps of tasks 1 and 5 in `round-1.txt` press no key.
6. **Choosing the bookmarks file in the system's file window** (W2). Done when the form of import has a button that opens it, and typing the place still works. **Done in issue #472:** the button "Choose a file"; its page test is in `tests/bookmarks_page.rs`. Still to be seen: the window on a Linux desktop and on Windows.
7. **The welcome page of a build without blocking lists** (W3). Done when the page does not say that the browser blocks while it does not.
8. **A site whose certificate has run out** (W4). To find out why it gets the warning about the certificate in some runs and, in others, the page that offers to open it without encryption or the page that says the browser could not tell why. Done when the cause is written down, on Linux and on Windows, and an issue for the cure exists. **Done in issue #472 for Linux:** the site resets about one connection in three before the certificate arrives (W4 row), and the cure is issue #506, which is done: the engine tries once more (W4 row). On Windows it was not tried.
9. **The message for words typed into the address field** (W5), **the row for the place** (W6). Done when the message appears at the field, the label "No place chosen" opens the settings with the row for the place in view, and the list of towns is in view when it opens. **Done in issue #472:** the message stands under the address field; the page that the label opens is scrolled to the row for the place, and the form and the towns are brought into view when they open.
10. **Small things seen in the window** (W8, W9), in one ticket: the version shown in About; the title under the close button; the hint over the star; the stray tick; the confirmation that stands twice; and a look at why some of Wikipedia's icons are black squares. **Done in issue #472 for four of the six:** the version (0.2.0), the title, the hint and the confirmation. The stray tick is a fault of Iced's software renderer and the black squares need the engine to paint `mask-image`; the cause of each is written in the W9 row, and each has an issue of its own (#500 for the tick, #501 for the masks).
11. **Run the round.** Done when ten summary boxes and five notes forms exist, and `research-findings-round-1.md` is merged.
12. **After the round:** rewrite section 4.4 of the UX direction from the findings, and answer the questions of section 10 in the documents that asked.

## 13. Assumptions and limits

- **Nothing here has been tried with a person.** The cards, the hints and the times given to each part are judgements. The rehearsal of section 7.1 is their first test, and the script asks that what it shows be written down.
- **The guess of section 3 is a guess.** It was chosen because the five tasks of the issue fit it, not because anything shows that such people will come first.
- **The two studies of section 2** asked people in the United States, in 2018 and 2021, about what they did and believed. They are used here to choose questions, and nowhere as a description of this browser's users.
- **The advice on method** comes almost wholly from one publisher, the Nielsen Norman Group. It is the most cited source for small tests of this kind, and its rules were followed where they could be; another school might run the sessions differently.
- **That more people agree when nothing is recorded** (section 5) is an assumption. So is the statement that most people search from the address field (W5).
- **The walk of section 7.4 was done on Linux,** in a virtual display, with a development build. The test is on Windows with a release build. What the walk showed about the window's own pages should hold there, since they are drawn by the same code; what it showed about W10 may not, and what it showed about W4 depends on the site's own resets, which a Windows computer may meet at another rate.
- **The ten things of section 7.4 were seen by one person** who knew what to look for. A participant may pass over some and stop at others that are not on the list. That is what the test is for.
- **The places clicked in the walk's script** are those of one build and one window size. When the window changes, the script has to be changed; its page says how.
- **The tasks need the internet and four sites that the project does not run.**
- **The thresholds of section 7.2,** two of five, are a judgement.
- **Whether the plan's way of keeping notes is lawful where the sessions are held** has not been checked by a lawyer. Section 5 says what is kept so that one can check it.

## Sources

Fetched on 19 December 2026. A quotation under a source is the passage a sentence above rests on, in the source's words.

<!-- sources: generated from the ledger -->

- [1] https://www.nngroup.com/articles/why-you-only-need-to-test-with-5-users — Nielsen Norman Group: Why You Only Need to Test with 5 Users (Jakob Nielsen, 18 March 2000)
  - "The best results come from testing no more than 5 users and running as many small tests as you can afford."
  - "After the first study with five participants has found 85% of the usability problems, you will want to fix these problems in a redesign."
  - "You need to test additional users when a website has several highly distinct groups of users. The formula only holds for comparable users who will be using the site in fairly similar ways."
  - "The most striking truth of the curve is that zero users give zero insights."
- [2] https://www.nngroup.com/articles/thinking-aloud-the-1-usability-tool — Nielsen Norman Group: Thinking Aloud: The #1 Usability Tool (Jakob Nielsen, 2012)
  - "No special equipment is needed; you simply sit next to a user and take notes as he or she talks."
  - "Shut up and let the users do the talking."
  - "Prompts and clarifying questions are usually necessary, but from an untrained facilitator, such interruptions can very easily change user behavior."
- [3] https://www.nngroup.com/articles/success-rate-the-simplest-usability-metric — Nielsen Norman Group: Success Rate: The Simplest Usability Metric
  - "Although small tests give you ample insight into how to improve design, such tests do not generate the sufficiently tight"
  - "the extra time it takes for users to verbalize their thoughts contaminates task time measures"
- [4] https://www.nngroup.com/articles/interview-sample-size — Nielsen Norman Group: How Many Participants for a UX Interview?
  - "for many exploratory-research studies, 5 participants are too few"
  - "Additionally, after analyzing 12 transcripts, the codes created remained complete and stable, despite subsequent interviews."
  - "start small and analyze as you go, so you can stop once you’re no longer learning anything new"
- [5] https://www.nngroup.com/articles/pilot-testing — Nielsen Norman Group: Pilot Testing: Getting It Right (Before) the First Time
  - "runs through a session or two in advance of the main, scheduled study"
- [6] https://www.nngroup.com/articles/task-scenarios-usability-testing — Nielsen Norman Group: Turn User Goals into Task Scenarios for Usability Testing
  - "Task scenarios that include terms used in the interface also bias the users."
  - "Provide the participant with all the information that she needs to complete a task, without telling her where to click."
- [7] https://www.nngroup.com/articles/talking-to-users — Nielsen Norman Group: Talking with Participants During a Usability Test
  - "The facilitator does not answer the user’s question; rather, they bounce the user's question back to them."
  - "What would you do if you were really doing this on your own?"
- [8] https://www.nngroup.com/articles/time-budgets-for-usability-sessions — Nielsen Norman Group: Time Budgets for Usability Sessions (Jakob Nielsen)
  - "The typical user test is 60–90 minutes. After that, users get tired"
  - "Subjective ratings are weak data in the first place."
- [9] https://www.nngroup.com/articles/interviewing-users — Nielsen Norman Group: Interviewing Users (Jakob Nielsen, 25 July 2010)
  - "The critical failing of user interviews is that you're asking people to either"
  - "Ask users to recall specific instances in which they faced a particularly difficult case or when something worked particularly well."
  - "you can't ask "Would you use (potential future) feature X?" because users can't predict something they haven't seen"
- [10] https://www.nngroup.com/articles/employees-user-test — Nielsen Norman Group: Employees as Usability-Test Participants
  - "Their feelings for these team members may influence their behavior during the study."
- [11] https://www.nngroup.com/articles/informed-consent — Nielsen Norman Group: Obtaining Consent for User Research
  - "The **researcher** informs the participant about what involvement in the study entails and the potential consequences of participating."
  - "you should always give the participant a copy of the signed consent form, so they can refer to it after the study"
  - "consider a modular consent structure, allowing participants to consent to certain parts or aspects of the study but not others"
- [12] https://www.nngroup.com/articles/how-to-rate-the-severity-of-usability-problems — Nielsen Norman Group: Severity Ratings for Usability Problems (Jakob Nielsen, 1 November 1994)
  - "The **frequency** with which the problem occurs: Is it common or rare?"
  - "My experience indicates that severity ratings from a single evaluator are too unreliable to be trusted."
- [13] https://www.usenix.org/system/files/conference/soups2018/soups2018-mathur.pdf — Mathur, Vitak, Narayanan and Chetty: Characterizing the Use of Browser-Based Blocking Extensions To Prevent Online Tracking (SOUPS 2018)
  - "most Ad blocker users adopt these extensions primarily to improve their UX on the web and not to block"
  - "Only about two-fifths (180/480) of participants who took"
  - "they never attempted to fix and access the website when"
  - "It depends if I really want to access"
- [14] https://petsymposium.org/popets/2021/popets-2021-0049.pdf — Story, Smullen, Yao, Acquisti, Cranor, Sadeh and Schaub: Awareness, Adoption, and Misconceptions of Web Privacy Tools (Proceedings on Privacy Enhancing Technologies 2021, issue 3)
  - "we conducted a demographically-stratified survey of 500"
  - "In this case, displaying the number of ads"
  - "can only determine their location if websites access it"
  - "testing the tool with"

<!-- sources: end -->
