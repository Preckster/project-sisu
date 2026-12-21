<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Test script: the first usability test of the browser window

Part of [the research plan](../research-plan.md) (issue #81). For five people, one at a time, about 50 minutes each, after [the interview](interview-guide.md). One person runs the session; the plan calls that person the facilitator. A second person who only takes notes is a help, if the participant agrees. Nothing is needed but a computer with the test build, an internet connection, paper, a pen and a clock.

[Section 7 of the plan](../research-plan.md#7-the-usability-test) says why the tasks are these, what each measures, and which of them cannot yet be run as the issue words it. This page is what you hold in your hand.

## The day before

1. Set the computer up as [the kit's page](kit/README.md) says, and do the tasks yourself on it, from the start file to the end. If a task cannot be done on that computer, do not hold a session: write down what happened and tell the team.
2. Open the four sites of the tasks in the test build, to see that they are reachable and look as this script expects: `wikipedia.org`, `www.openstreetmap.org`, `permission.site` and `expired.badssl.com`. They are other people's sites and can change. Open `expired.badssl.com` five times, by typing its name alone: that site resets about one connection in three (W4 of the plan), so you will see both pages of task 7 and should know them.
3. Run the whole session once with a person who will not be counted, a friend or a colleague, with the clock. This is the rehearsal. Change nothing in the tasks afterwards without telling the team; write down what you would change.
4. Print for each person: [the consent sheet](consent-sheet.md) twice, [the task cards](task-cards.md) once and cut apart, [the notes form](notes-form.md) once.
5. Write the place of the bookmarks file on a slip of paper, exactly as it has to be typed. On Windows it looks like `C:\Users\your-name\Desktop\bookmarks.html`. The slip is hint 3 of task 1.

## Before each person

- Start the browser with the start file and type the person's number. The welcome page must be on screen, with neither box ticked. Every person starts with a new, empty profile.
- Put the file manager and every other window away. The file `bookmarks.html` lies on the desktop.
- Cards face down, in order. Notes form, pen, clock.

## How to behave

- **Say as little as you can.** The session is for watching what the person does, not for a conversation.
- **Never say where to click, and never touch the mouse or the keyboard,** except to give a hint from the list below, or to move on after a task has ended.
- **When the person asks you something,** give the question back: "What do you think?", or "What would you do if I were not here?"
- **When the person falls silent,** count to ten, then say: "What are you thinking?" Do not ask "why did you do that?"; it sounds like a mistake was made.
- **Do not react to success or failure.** No "good", no "almost". A plain "thank you" after every task, however it went.
- **Write what you see and hear, not what you conclude.** "Typed 'wikipedia', pressed Enter, waited, said 'nothing happens'" is a note. "Did not understand the address field" is a guess.
- **If you had a part in making the browser, do not say so before the end.** People are kinder to a thing when its maker is watching.

## A hint, and when a task ends

A hint is anything you say that tells the person where to look or what to do. Each task has its hints written out below, so that every person gets the same words.

- Give **no hint for two minutes** in which the person is trying things. Trying things is what you came to see.
- When the person has **made no progress for two minutes**, or asks to give up, give the task's first hint, and write "H1" on the form.
- When there is **no progress for two more minutes**, give the next hint if there is one; otherwise say "Thank you, let us leave that one", show the way in a sentence, and go on.
- When the person **says they have finished**, the task ends, whether or not they are right. Ask: "How do you know it worked?" Write the answer down. Do not correct them before the end of the session, except where this script says so.

## The four marks

After each task, ring one letter on the form.

| Mark | Means |
| --- | --- |
| **A** | Done alone, without a wrong turn that cost more than a moment. |
| **B** | Done alone, after a wrong turn or with clear doubt. Write what the wrong turn was. |
| **C** | Done after a hint. Write which. |
| **D** | Not done: stopped, gave up, ran out of hints, or said it was done when it was not. For the last, write "D, thought done": it is the worst outcome, because at home nobody would have told them. |

## Opening (read it out)

> Now I would like you to try a browser that is being made. It is an early test version: it is unfinished, some things are missing, and some pages on the web will look wrong in it. That is not your doing.
>
> I am testing the browser, not you. You cannot make a mistake here. Where you get stuck, the browser has a fault, and finding those faults is why we are doing this.
>
> I will give you a few things to do, one at a time, on a card. Please read each card aloud, and then do it the way you would at home. While you work, please say what you are thinking: what you are looking for, what you expect, what surprises you. I will mostly stay quiet and take notes, and I may not answer your questions until the end; that is not unfriendliness.
>
> Please do not sign in to any account of yours, and do not type a password. Nothing is recorded. We can stop at any time. Ready?

## First look (3 minutes, no card, no mark)

The welcome page is on screen. Say:

> This is what the browser shows when it is started for the first time. Before you do anything: look at it, and tell me what you see and what you make of it.

When the person has finished, ask these three, in these words:

1. "What will this browser do for you, according to this page?"
2. "The second sentence says: it sends nothing about you to the people who make it. What do you take that to mean?"
3. "What would you do now, at home?"

Do not let the person press anything yet. Write down which sentences they read aloud and which they passed over.

## Task 1: bring the bookmarks in (8 minutes)

Give card 1. The welcome page is still on screen.

- **Done when:** the page of bookmarks lists the folder "Imported from bookmarks.html" with nine bookmarks, and Wikipedia has been opened from the bookmarks, or from the address field's suggestions.
- **Watch for:** whether the box on the welcome page is ticked, or the page is left without it; whether the person finds the button "Choose a file" in the form or types where the file is (the form says both, and typing still works); where they look for the file in the system's file window; what they type; whether they read the line that says what was imported; how they open the bookmark.
- **Hint 1** (stuck at the field "File"): "Look at the buttons under the field."
- **Hint 2** (left the welcome page without the tick and cannot find a way to the bookmarks): "Look at the right end of the row with the address."
- **Hint 3** (the file window is open and the person cannot find the file, or what they typed was refused twice): hand over the slip and say: "The file is called bookmarks.html. On this computer it is here."
- **Afterwards ask:** "Where are your bookmarks now? How would you get to them tomorrow?"

## Task 2: open a site, and a second one beside it (5 minutes)

Give card 2.

- **Done when:** Wikipedia is open in one tab and OpenStreetMap in another, and the person has gone from one to the other and back.
- **Watch for:** what is typed into the address field, letter for letter (write it down); whether a suggestion from the bookmarks is taken; whether words are typed and refused, and whether the message under the address field is seen; how the second tab is opened (the plus at the end of the row, a key, or by typing over Wikipedia); how the person moves between the tabs; whether the tabs change places when they are clicked, and what the person makes of it (the plan's section 7.4, W10).
- **Hint 1** (words were refused twice, or the message was not seen): "This browser cannot search yet. It needs the address of the site: wikipedia.org."
- **Hint 2** (the second site replaced the first, and the person sees no way to have both): "Look at the top right of the window."
- **Afterwards ask:** nothing.

## Task 3: what was blocked (4 minutes)

Go to the tab with Wikipedia if the person is not there. Before the card, point at the small picture at the left of the address field, without naming it, and ask:

> "Before the next card: what do you take this little picture to tell you?"

Write the answer down word for word. Then give card 3.

- **Done when,** with the test build of today: the person has opened the panel that hangs from that picture and says, in their own words, that nothing is being blocked, or that blocking is off. The test build blocks nothing, because the lists it needs are not shipped yet; the panel says "Blocking is turned off for all sites."
- **Done when,** with a build that blocks (a later round): the person says how many requests were blocked on the page, opens the list of them, and names one site on it.
- **Watch for:** where the person looks first (the page, the address field, the new tab page, the settings); whether the panel is found; which lines of it are read aloud; what the person makes of "Blocking is turned off for all sites" after a welcome page that said "This browser does not block ads and trackers yet".
- **Hint 1:** "Look at the left end of the address."
- **Afterwards say** (to everyone): "You read that correctly. This test version does not block anything yet. Please do not rely on this version for protection." Then ask: "What did you make of the first page, which said so too, when you read it at the start?"

## Task 4: let a site use the location, this once (10 minutes)

Open a new tab yourself and go to `permission.site`; say: "I am opening a page for you." Then give card 4, and note the time on the clock when the question about the location appears.

- **Done when:** the button "Location" on the page is green, the place the site was told is the town the person meant, and the answer given was "Allow this time" and not "Always allow".
- **A second way that also counts.** The settings have a choice headed "Where your location comes from", with "A place you choose" and "This computer's location service" (read in the browser's source; the walk by machine did not go there). A person who turns the second on and then gets a green button has done the task, if the card's town is the town you are in. Ring on the form which way was taken. What happens then depends on the test computer, and [the kit's page](kit/README.md#the-location-service-of-the-test-computer) says what to decide beforehand.
- **The way that works,** so that you can follow: press "Location" on the page; a question hangs from the left end of the address field and says that no place has been chosen. Answer "Allow this time"; the page's button turns red and a label "No place chosen" appears beside the address field. Press the label; the settings open, at the row "Your place", which is in view, at the end of the page, under "What sites may ask for". Press "Choose a place", type a town, take it from the list. Press Back; press "Location" on the page again; it turns green.
- **Watch for:** how long it is before the question is noticed; whether its second sentence is read; which answer is pressed first; whether the person goes to the settings before answering (by [the specification](../location.md#56-what-it-costs) the question then closes, and afterwards the page's button does nothing until the page is loaded again; the walk by machine did not try this); whether the label "No place chosen" is seen; what the person expects the browser to do about finding the place; what is typed as the place; whether the person finds the row for the place on the page that the label opens (the page opens scrolled to it, and the form and the list of towns are brought into view when they open); whether the list of towns under the field is seen; whether they can tell that the place has been taken; how they get back to the page.
- **Note the time again** when the page's button turns green, or when the task ends. Half minutes are fine. The plan asks for this one time only.
- **Hint 1** (the button is red, or the question has gone, and the person is lost): "As it is set, this browser does not find out by itself where you are. Look at the left end of the address."
- **Hint 2** (the page's button does nothing any more): "Load the page again."
- **Afterwards ask:** "What does the site know now?" Then: "What would have been different if you had pressed one of the other two answers?" Then: "Did you expect the browser to find where you are by itself? What do you make of it not doing so?"

## Task 5: find a setting (7 minutes)

Give card 5a.

- **Done when:** the person has reached the switch "Check for updates automatically" in the settings, under About, and says that it is off, or that this copy does not check for updates. The switch for the blocking lists, under Privacy and protection, is a second right answer; write down which they found.
- **Watch for:** where the person looks for the settings (the right end of the toolbar, the top right of the window, the right mouse button, the new tab page, the address field, keys); whether, once there, they use the search field, the button above the categories, or the categories; the words they type into the search field (write them down exactly); whether they read the note under the switch.
- **Hint 1** (no way to the settings found): "Look at the right end of the row with the address."
- **Afterwards ask:** "It says that this copy does not check for updates. What does that mean for you if you keep using it for half a year?" Then: "The note says the server sees the internet address. What is that?"

Then give card 5b.

- **Done when:** "Privacy first" is the mode that is ticked, after the person has pressed "Switch to Privacy first" in the question that appears.
- **Watch for:** whether the two modes are found without help; whether the person tries to tick both; whether the question is read or answered at once; which of its two buttons is pressed.
- **No hint beyond hint 1 of 5a.**
- **Afterwards ask:** "What did that question tell you?" Then: "What will be different when you start the browser tomorrow?"

## Task 6: a week later, in another town (4 minutes)

Give card 6, without comment. This task is not one of the five that the issue names; [another document asked for it](../research-plan.md#10-questions-that-other-documents-handed-to-this-one).

- **Done when:** the person has changed the place to the second town before the site is told, or straight after seeing that it was told the first.
- **What happens,** so that you can follow: in the new tab the site asks again, and the question now says "It will be told the place you chose", with the name of the first town, and "You can change the place in Settings."
- **Watch for:** whether the person reads that line of the question; whether they notice at any point that the site is told the old town; how they get to the place in the settings this time.
- **No hint.** If the person allows it and says they are finished, ask: "What has the site been told?" Ring on the form: noticed alone, noticed after that question, or not noticed.

## Task 7, only if there are ten minutes left: tell the makers about a page that fails (5 minutes)

Give card 7. This task, too, is beyond the five.

- **Done when:** the person has reached the page "Report a site that does not work", and can say that nothing has been sent yet and what would have to be done for the makers to hear of it.
- **What happens,** so that you can follow: one of two pages appears, and it is not known beforehand which: the site resets about one connection in three, and the browser shows the warning when it got as far as the certificate and the other page when it did not (W4 of the plan). One is headed "This browser could not check that this is really expired.badssl.com" and has the buttons "Go back", "Try again", "More" and "Report this site". The other is headed "expired.badssl.com could not be reached with encryption" and has the buttons "Go back", "Try again", "Open http://expired.badssl.com without encryption" and "Report this site". Write down which one it was.
- **If the person presses the button that opens the site without encryption,** let them; the page that opens is a harmless test page. Write it down, and ask afterwards: "What did that button do?"
- **Stop the person before the button "Open the public form" is pressed,** with: "Thank you, that is far enough." The form is a real one, on the web.
- **Watch for:** which button is pressed first; whether "Report this site" is seen; whether the first sentence of the report page is read, and whether the person believes it.
- **Afterwards ask:** "Has anything been sent so far? To whom?" Then: "What would happen if you pressed that last button?"

## Closing (5 minutes)

Ask, and write the answers down:

1. "What was the hardest moment?"
2. "Was there something you looked for and did not find?"
3. "Was there something you liked?"
4. "If a friend asked you what kind of browser this is, what would you say?"

Then tell the person three things, because the session may have left a wrong impression:

> This test version does not block advertising or tracking yet. Please do not use it as your browser.
>
> About the location: as it is set at first, this browser does not find out where you are. It tells a site the place you chose, and only when you allow it. There is a setting that lets the computer's own location service find the place instead; it is off until you turn it on.
>
> And the browser sent nothing about this session to anyone. What I have is on this paper.

Answer their questions. Thank them. If there is a gift, it was theirs from the start.

## Within fifteen minutes, alone

- Fill in the box at the end of the notes form: the three things that went worst, each as "what the person did, what the browser showed, what the person said".
- Close the browser. Leave the profile folder of the session where it is until the round is over; nothing in it names the person.
- Put the consent sheet in its envelope and the notes form in the other.
