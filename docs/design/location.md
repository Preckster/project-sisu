<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Research: the location: where a position comes from, and what finding it sends

- **Status:** proposed; it becomes the team's recommendation when its pull request is merged
- **Date:** 16 December 2026
- **Issue:** [#335](https://github.com/Preckster/project-sisu/issues/335)
- **Builds on:** [the specification of permission prompts](ux/permission-prompts.md), rules PQ1, PQ3, PQ4, PA1, PA4, PA6, PX3 and PX5, its section 15 and note 5 of its section 17; [the specification of the requests the browser makes on its own](own-requests.md), rules UR1, UR3 and UR4 and its section 3.6; [the specification of settings](ux/settings.md), rules EL8, ER3 and ER7; and [the UX direction](ux-direction.md), section 5.7
- **Touches:** #79 (settings), #172 (the privacy notice), #81 (the usability test), and the window's part of the engine's `GeolocationDelegate`, which has no issue yet

A site can ask where the person is. The question for that is specified and built, and the browser does not ask it: the specification of permission prompts forbids it until it is known and stated where a position comes from on each system, and whether finding one sends anything from the computer ([its rule PQ3](ux/permission-prompts.md#32-the-rules)). This document settles that. It compares the three places a position can come from (the system's location service, a network location service that the browser asks itself, and a place that the person chooses), by what each sends, to whom, and what it needs from the person. It recommends one as the usual value, says what the question says for it, and lists the pieces of work to file. Each rule has a short name (LO2, LP4, LQ1 and so on) so that code, tests and review comments can point at it. The names begin with L, which no other document here uses.

It is research and a recommendation. Nothing in it is built, nobody has been asked about it, and no other browser was run for it: what other browsers and services do is taken from their makers' pages and, for Firefox and LibreWolf, from one file each. Where a number or a wording is a judgement and not a finding, the text says so, and [section 11](#11-assumptions-and-limits) collects those places.

## In brief

| Question | Answer |
| --- | --- |
| Where can a position come from? | From the system's location service (on Windows, Microsoft's; on Linux, GeoClue); from a network location service that the browser asks itself, with the Wi-Fi networks in range or the internet address alone; or from a place that the person has chosen ([section 4](#4-where-a-position-can-come-from)). |
| What does each send, and to whom? | The system's service: on Windows, Microsoft says the computer sends it location information, nearby Wi-Fi networks and routers, mobile masts and the internet address while the service is on; on Linux, GeoClue asks whichever services the computer's set-up names. A network service: the same kinds of thing, sent by the browser to a provider the makers chose. A chosen place: nothing ([section 4.4](#44-side-by-side)). |
| Which is recommended as the usual value? | **A place the person chose,** in Settings: a town from a list that is in the build, or coordinates typed in. It is kept on the computer, it is the same on every system, and finding it sends nothing to anybody ([section 5](#5-the-recommendation)). |
| What does the question say for it? | One line more than today: "It will be told the place you chose: Tampere, Finland. You can change the place in Settings." With no place chosen yet, the line says so and says where to choose one, and the site is told that the location is not known until there is one ([section 6](#6-what-the-question-says)). |
| And the system's service? | A choice in Settings, off until the person turns it on, with words that say who is sent what. It is for people who need a position that moves with them. An allowance given for a place is not carried over to it ([section 6.3](#63-with-the-systems-service), LO5). |
| And a network service of the browser's own? | Not offered. It would be a fourth request of the browser's own, to a host that is not the makers', carrying the most telling thing the browser would ever send, and it needs an agreement with a provider or its leave. **[owner]** ([section 6.4](#64-not-offered)). |
| What does the browser do today? | It refuses every request for the location without a question. One finding: on Linux the window is built with the engine's GeoClue source and installs nothing in its place, so offering the location by the one-line change that the code's own comment describes would have the engine ask GeoClue for positions under a question that says nothing about it ([section 3](#3-what-the-browser-does-today)). |
| What is for the owner? | Two things marked **[owner]**, both kept out of the recommendation, and four notes ([section 9](#9-for-the-owner)). Ten pieces of work are listed for the orchestrator to file ([section 10](#10-implementation-issues-to-file)). |

## 1. What issue #335 asks for, and where it is

| The issue asks for | Where |
| --- | --- |
| What the window and the engine do today (`GeolocationDelegate`, `geoclue.rs`) | [Section 3](#3-what-the-browser-does-today) |
| The Windows location service: what it sends, to whom, and what Windows settings govern it | [Section 4.1](#41-the-systems-location-service) |
| A network location service: which providers exist that need no account from the person, their terms and what they keep | [Section 4.2](#42-a-network-location-service-that-the-browser-asks-itself) |
| A position the person types or picks, with nothing sent | [Section 4.3](#43-a-place-the-person-chooses) |
| The options compared by what each sends, to whom, and what it needs from the person | [Section 4.4](#44-side-by-side) |
| A recommendation: one usual value | [Section 5](#5-the-recommendation): rules LO1 to LO5 and LP1 to LP6 |
| The question's words match what the recommended source sends | [Section 6](#6-what-the-question-says): rules LQ1 to LQ4, three drawings of the question, one of a label, and every word. The model holds each line of the question against what its source sends, in every state it sweeps, and fails where they disagree |
| The implementation issues to file | [Section 10](#10-implementation-issues-to-file) |
| What is the owner's to approve, marked and kept out of the usual value | [Section 6.4](#64-not-offered) and [section 9](#9-for-the-owner) |

## 2. Words used here

| Word | Meaning |
| --- | --- |
| A position | A point on the earth as a page is given it: a latitude, a longitude, and how accurate they are, in metres. |
| A source | Where the browser gets a position from when a site that is allowed asks for one. |
| The system's service | The location service of the system the browser runs on: on Windows, Microsoft's; on Linux, GeoClue. |
| A network location service | A provider on the internet that is sent what a computer can see of its surroundings (the Wi-Fi networks in range, mobile masts) or only its internet address, and answers with a position. |
| A place | A name and a point that the person has chosen in the browser: a town from a list, or coordinates. |
| The usual value | What a setting holds in a new profile, in the sense of [the specification of settings](ux/settings.md). |
| The makers | Whoever builds and publishes the browser, as in [the specification of own requests](own-requests.md#2-words-used-here). |
| The question | The question of [the specification of permission prompts](ux/permission-prompts.md#3-the-question), for the kind "location". |

## 3. What the browser does today

The code was read on `dev` at commit `ada9395fa5`, on 16 December 2026, and what is said here of the files named was held against commit `dd5221607e` later that day. It was read, not run, and only the files named were looked at.

| What | What was found | What follows |
| --- | --- | --- |
| Who is asked for a position | The engine asks a `GeolocationDelegate` (`components/servo/geolocation_delegate.rs`) for one position (`request_position`) and tells it when a page starts and stops watching (`start_watch`, `stop_watch`). A window can supply its own with `WebViewBuilder::geolocation_delegate` (`components/servo/webview.rs`) | The window can be the one that answers. Nothing in the engine has to change for the usual value |
| What the window supplies | Nothing. `make_view` in `preck/shell/src/engine.rs` sets `delegate` and `clipboard_delegate` and no other, so the engine uses its own `DefaultGeolocationDelegate` | The first piece of work ([section 10](#10-implementation-issues-to-file), 1) |
| What the engine's own does | On Linux, in a build with the feature `geolocation`, it asks GeoClue over D-Bus (`Geoclue::singleton` in `components/servo/geoclue.rs`), at GeoClue's level "exact" when a page asks for high accuracy and at "city" otherwise, and names itself to GeoClue with the setting `embedder_name`. On every other system it answers "No geolocation backend is available." (`default_position_response`), unless the test settings `dom_geolocation_test_position_enabled` and its companions supply a fixed position | On Windows there is no source. On Linux there is one, and what it sends is decided outside the browser ([section 4.1](#41-the-systems-location-service)) |
| Whether that source is in the window | It is. `geolocation` is among the engine features of `preck/shell/Cargo.toml`, and `Engine::with_blocker` in `preck/shell/src/engine.rs` turns `dom_geolocation_enabled` on, since issue #322 | [The row for the person's position in section 3.6 of own requests](own-requests.md#36-requests-the-system-makes-for-the-browser) says that the feature is off in the engine; in the window it no longer is ([section 10](#10-implementation-issues-to-file), 5) |
| Why no site gets a position | The list `OFFERED` in `preck/shell/src/permission/mod.rs` holds notifications and the clipboard, so a request for the location is refused without a question. The comment above it says: "turning the location on is a change to this list and to nothing else" | **A finding.** On Linux that one change would have the engine ask GeoClue for a position whenever a site is allowed, under a question that says nothing of what GeoClue sends, or to whom. Whether GeoClue would answer was not tried. The location must not join the list before the window answers for positions itself (LO3, LQ4) |
| What a position holds | `GeolocationPositionData` in `components/shared/embedder/geolocation.rs`: accuracy, latitude, longitude, and four values that may be absent: height, its accuracy, direction and speed. It holds no time; `components/script/dom/geolocation/geolocation.rs` notes the time itself | A place can be told as it is (LP3) |
| What a page can hint | The delegate is handed `GeolocationRequestOptions::high_accuracy` and nothing else. The page's two other hints stay in `geolocation.rs`: how long it will wait, and how old a position may be. For the second the engine keeps the last position that the page was told (`cached_position`) and gives it again without asking the delegate | Nothing to decide for a place. A page can be told a place once more after the person has changed it; the standard allows that, and the window does not see it (LP3) |
| When a page is told | The engine asks for permission by the way that does not stop the page (`request_permission_to_use_async` in `geolocation.rs`), holds a single request back while its document is not visible (`deferred_until_visible`), and drops what a watching page is sent while its document is not visible (`document_can_receive_positions`) | As [section 15 of permission prompts](ux/permission-prompts.md#15-what-this-needs-from-the-browsers-engine-and-the-window) found. A page that watches from a tab that is behind has to be told when it comes to the front (LP3) |
| What "accuracy" means | The comments on `GeolocationPositionData::accuracy` and on `altitude_accuracy` say "at the 95% confidence level". The W3C's document, as read for this one, says of the first: "A non-negative double that represents the accuracy value indicating the 68% confidence level in meters (1 standard deviation)."[1] | The comments and the standard differ. A small correction ([section 10](#10-implementation-issues-to-file), 8); the figures of LP4 are judgements either way |
| What Windows would need | The library `windows` (0.62) is a dependency of the workspace, and the window uses four `Win32` parts of it (`preck/shell/Cargo.toml`). No use of `Windows.Devices.Geolocation` was found in `preck/shell` | New code, and a new part of that library, for the system's service on Windows ([section 10](#10-implementation-issues-to-file), 6) |

## 4. Where a position can come from

The W3C's document on the location leaves the source open: "Common sources of location information include Global Positioning System (GPS) and location inferred from network signals such as IP address, RFID, WiFi and Bluetooth MAC addresses, and GSM/CDMA cell IDs, as well as user input."[1] It adds: "The API itself is agnostic of the underlying location information sources, and no guarantee is given that the API returns the device's actual location."[1] So each of the three below is a source that the standard has in mind, user input among them.

### 4.1 The system's location service

**On Windows, the position is found by Microsoft's location service, and the settings are Windows' own.** Microsoft's help page has a part for Windows 11 and a part for Windows 10; every sentence quoted from it here is from the part for Windows 11.

- **What it works from.** "When location services are turned on, it will use a combination of global positioning service (GPS), nearby wireless access points and routers, cell towers, IP address, or default location to determine your device’s location."[2]
- **What it sends, and to whom.** "If location services is turned on, your device sends location information along with nearby wireless access points, routers, cellular towers, and IP address to Microsoft after removing any data identifying the person or device from which it was collected."[2] And: "This de-identified location information is used to improve Microsoft location services and may be shared with our location service provider partners, currently HERE and Skyhook, to improve the location services of the provider."[2]
- **What a Microsoft account adds.** "If an app or feature accesses the device's location and you are signed in with your Microsoft account, your last-known location information is also saved to the cloud."[2] A browser that asks Windows for a position is such an app.
- **Which settings govern it.** Consent "is configured in Windows Settings > Privacy & security > Location. It can be set at the device level, the user level, or the individual app level."[3] An administrator decides for the device: "you can use the Location services setting to control whether the location service can be used on this device."[2] Each person decides for their account: "If users turn off Let apps access your location, no apps are given location information."[2] A browser that is installed in the ordinary way gets no switch of its own: "Desktop apps are a specific type of app that do not support per-app control over precise location access."[2] With the service off: "Windows and apps will not have access to device location, and some apps may not be able to access information about Wi-Fi networks."[2]
- **What Windows shows.** "When one or more apps are currently using your device location through the Windows location service, you'll see the location icon in the notification area of your taskbar."[2] And Windows can ask a question of its own. With its service off: "Apps can request access to your location even when Location services is turned off. When this happens, a prompt is shown the first time an app requests location on the device."[2] The person can turn those prompts off, and the page adds: "This setting does not affect app permissions prompts when location services are turned on."[2]
- **What a program is asked to do.** Microsoft's pages for developers: "Always call RequestAccessAsync before attempting to access location data."[4] Of a person who has not consented, the page on the change says that "the first time Windows.Devices.Geolocation.Geolocator.RequestAccessAsync is called, a one-time-per-app system prompt will be displayed."[3] It opens its list of advice with "In short, we encourage you as an app developer to make the following changes to your app's code."[3] and the list holds: "Don't make a Wi-Fi scan call within your app unless strictly necessary."[3] and "If you're using a Wi-Fi scan for location purposes, then replace that scan with a Location API call."[3] When access is refused, the program is to send the person to Windows' settings: "You can do that by passing the string "ms-settings:privacy-location" to the Launcher.LaunchUriAsync method."[3] That page is written in the future tense throughout. Whether its prompt and the one of the help page are the same was not found out, and neither was seen.
- **What the program learns about the answer.** Each position names its origin, and "reflects the provider currently delivering location data. The system selects a single provider based on availability, cost, accuracy, and reliability, and may switch to a different source if conditions change."[5]

Three things follow for a browser. The person may meet two questions the first time: the browser's, for the site, and one of Windows', for the browser. What leaves the computer is sent by Windows to Microsoft, not by the browser, and the browser can say of it only what Microsoft says. And the browser cannot say that nothing is kept: the pages read say what is sent and what it is used for, not for how long.

**On Linux, the position is found by GeoClue, and who is asked over the internet depends on the computer.** Debian's manual page for GeoClue 2.8.2 describes a source for Wi-Fi with a setting for the "URL to wireless geolocation service compatible with the Ichnaea API", and says: "If not set, defaults to an URL set in the build configuration. If an URL is not set here or in the build configuration, the wifi and 3g sources will be disabled."[19] Mobile masts go the same way: "The 3G source uses the wireless geolocation service URL defined in the "wifi" section."[19] The source for the internet address alone has three methods, of which one asks the same place, "Use the Ichnaea API with the URL from the wifi source.",[19] and another asks somebody else: "Use the location determined by Google Maps."[19] So the providers are whoever built or set up GeoClue on that computer chose, there may be more than one, and the browser cannot name them. The manual page does not say what a request holds.

The service after whose interface that setting is named was Mozilla's: "In 2013, Mozilla launched MLS as an open service to provide geolocation lookups based on publicly observable radio signals."[15] In March 2024 Mozilla wrote that "we have made the decision to retire the service", that from that day "we will stop granting new API access keys", and that from 12 June 2024 it would "only be available for Mozilla’s use cases".[15] This document did not try whether it still answers. One service that offers the same interface describes itself in [section 4.2](#42-a-network-location-service-that-the-browser-asks-itself).

### 4.2 A network location service that the browser asks itself

Here the browser does what the system's service does, by itself: it collects what the computer can see and sends it to a provider. Google describes its own: "The Google Geolocation API returns a location and accuracy radius based on cell tower and WiFi access point data sent in a POST request."[12] For each Wi-Fi network the request holds "The MAC address of the WiFi node. It's typically called a BSS, BSSID or MAC address."[12] One of its fields "Specifies whether to fall back to IP geolocation if WiFi and cell tower signals are missing,"[12] so the internet address serves when nothing else does. Mozilla's help page lists what Firefox sends to Google's location services in three lines: "your computer’s IP address," then "information about the nearby wireless access points, and" then "a random client identifier, which is assigned by Google, that expires every 2 weeks."[7]

None of the providers below needs an account from the person. What differs is what the makers would need, and what the provider says it keeps.

| Provider | What is sent to it | What the makers would need | What it says it keeps |
| --- | --- | --- | --- |
| Google's Geolocation API | Wi-Fi networks in range, mobile masts; the internet address, which every request carries[12] | An account with billing, and a key in every request: "you need to enable billing for your project and include an API key or OAuth token with requests."[13] Google's page of policies "lists requirements for applications developed with the Geolocation API", and says that its use "is governed by your Agreement with Google."[14] | Not read for this document |
| Mozilla's Location Service | The same | A key, and Mozilla wrote in March 2024 that it would grant no new ones[15] | |
| beaconDB | The same. It "hosts an endpoint at https://api.beacondb.net/v1/geolocate which is compatible with MLS/Ichnaea’s API."[16] | No key. Its maker asks something else: "Instead of using API keys to control access like Mozilla did, BeaconDB expects clients to be pre-configured with a reasonable user agent."[18] And on its front page: "please make sure to set a user agent to identify your client!!"[16] | "These logs use NGINX’s default log format, which include your IP address, the date and time, the URL requested and your browser’s user agent. HTTP server logs are automatically deleted after 28 days."[17] And: "I do not record any identifying information submitted in the request body, such as what MAC addresses were queried or what location was returned."[17] |
| ip-api.com, for the internet address alone | The internet address | No key: "There is no API key required."[21] But: "The use of the API is strictly limited for a non-commercial purpose and in a non-commercial environment."[20] And without encryption: "HTTPS is not available on this free endpoint."[21] | "To protect and rate-limit the API we store the network IP address of your client in memory (RAM) for up to 1 minute."[20] |
| DB-IP's free API, for the internet address alone | The internet address | No key is shown in its example. It answers with names, not with a point, and has a limit: "It provides a simple IP to country, state and city mapping and is limited to 500 daily requests."[22] | Not stated on the page read |

Three things are to be said about the table.

1. **beaconDB is one person's work, and says so.** "This is a passion project funded by donations."[17] "please note that beaconDB is experimental and may be inaccurate or unreliable".[16] Where it knows no Wi-Fi network, "it will fallback to an approximate cell tower location sourced from MLS’ final data dump, or an IP-based estimate as a last resort."[16] Its maker welcomes being a program's usual service and asks one thing for it: "If you'd now like to set BeaconDB as a default all I ask is that clients include some basic debug information."[18] That one thing is the name of the program in each request, which the browser's own requests leave out on purpose ([own requests, "In brief"](own-requests.md#in-brief): "no name of the application").
2. **A lookup of the internet address gives a site little that it does not have.** A site sees the address a request comes from. Microsoft's page on its own browser says so: "Some websites may estimate your imprecise location using information like your IP address without Microsoft Edge asking your permission."[6] A browser that asks a third party for such an estimate adds a request and a recipient, and hands the site roughly what the site could have worked out.
3. **For this browser, any of them is a new request of its own.** [Rule UR1 of own requests](own-requests.md#4-the-rules-about-the-list) allows three and no others, and its rule UR3 one host, the makers'. A request to a location provider would be a fourth, to somebody else's host, and it would carry what identifies the Wi-Fi networks round the person's home. By its rule UR4 that is a change to that document first, and to the privacy notice.

### 4.3 A place the person chooses

The person says where they are, once, and the browser tells that to the sites they allow. Nothing is found, so nothing is sent to find it.

- **The standard counts it.** "user input" is in its list of common sources.[1]
- **Windows has it.** "You can set a default location for your device that Windows, apps, and services can use when a more exact location can't be detected using GPS or other methods. This is highly recommended for devices that do not have Wi-Fi and for desktop computers."[2] The person sets it thus: "Select a point on the map where the device is located or manually type in your address."[2] A program can read it, "the location manually entered into the system by the user, to be utilized if no better options exist",[4] and a position that came from it says so: "The position was obtained from the user's manually-set location."[5]
- **GeoClue has it.** A source of its own "reads location from "geolocation" file in /etc."[19]
- **No browser's page read for this document offers it as a setting of the browser** ([section 4.5](#45-what-other-browsers-say)). That is a statement about four pages and two files, not about every browser.

What it costs is in [section 5.6](#56-what-it-costs). The largest cost is plain: a place is where the person said they are, not where they are.

A place could also be picked on a map. A map has to come from somewhere: either its pictures are fetched from a map service as the person moves over it, which tells that service where the person is looking, or the map is in the build. Natural Earth publishes map data of which it says: "All versions of Natural Earth raster + vector map data found on this website are in the public domain."[23] A map in the build is possible, then, and is left for later ([section 10](#10-implementation-issues-to-file), 10). A list of towns needs far less.

### 4.4 Side by side

From the model ([location/model](location/model/README.md)). "What the makers would need" is what this document marks **[owner]**: anything other than "Nothing" there is the owner's to approve. What GeoClue is said to do is as much as its manual page says, and no more.

| Source | Who finds the position | What leaves the computer to find it | What the person has to do | What the makers would need | In this recommendation |
| --- | --- | --- | --- | --- | --- |
| A place the person chose | Nobody. The browser reads the place from its own settings | Nothing | Chooses a place once, in Settings: a town from a list in the build, or coordinates typed in | Nothing | The usual value (LO2) |
| The system's location service | The system: on Windows its location service, on Linux GeoClue | On Windows: Microsoft says that the computer sends location information, nearby Wi-Fi networks and routers, mobile masts and the internet address to Microsoft; Microsoft says that the last known location is saved to the cloud, for the Microsoft account that the person is signed in with. On Linux: GeoClue may ask one or more services on the internet, which the computer's set-up names | Turns it on in Settings; the system's own settings must allow it as well | Nothing | A choice, off until the person turns it on (LS1) |
| A network location service that the browser asks itself | A provider that the makers chose | The browser sends what identifies the Wi-Fi networks and mobile masts nearby, and its internet address, to the provider | Nothing | An agreement with the provider, or its leave, and a fourth request of the browser's own | Not offered. **[owner]** (LN1) |
| A lookup of the internet address alone, by the browser itself | A provider that the makers chose | The browser asks the provider, which sees its internet address | Nothing | The provider's terms, and a fourth request of the browser's own | Not offered. **[owner]** (LN1) |

### 4.5 What other browsers say

| Browser | Where its positions come from, in its maker's words or code |
| --- | --- |
| Microsoft Edge | "Windows can use information such as your IP address, nearby Wi-Fi access points, and GPS data, if available, to estimate your precise or imprecise location coordinates and pass this info to Microsoft Edge."[6] |
| Chrome | "If you allow sites in Chrome to use your location, Chrome sends information to Google Location Services to get an estimate of where you are."[9] The same page: "On your Windows or Mac computer, you may get a notification that 'Location is turned off in your Windows (or Mac) system preferences'."[9] |
| Firefox | Its help page: "By default, Firefox uses Google Location Services to determine your location by sending:" the three things of section 4.2, and "The name and location of the website you are visiting are never shared with Google Location Services."[7] Its code's starting values: the address of Google's service is set under the condition `!defined(ANDROID) && !defined(XP_WIN)`, and on Windows `geo.provider.ms-windows-location` is true.[8] The help page does not mention Windows' service, and the file shows starting values, not what Firefox does when Windows gives no position; this document relies on neither for more than that Firefox's maker names both kinds of source |
| Brave | "If you grant permission, the website will be sent an approximation of where you are located based on your IP address and information your operating system may provide, for example, the names of nearby WiFi access points."[10] And: "Your location is not sent to us in this process."[10] |
| LibreWolf | Its settings file says what it changes in Firefox: "replace google with beacondb as the default geolocation provide and prevent use of OS location services".[11] |

Edge, Chrome, Firefox and LibreWolf name a service, the system's or a provider's. Brave's page names none: it speaks of the internet address and of what the system provides. None of the five speaks of a place set in the browser.

## 5. The recommendation

**The usual source is a place the person chose. The system's service is a choice that the person can make in Settings. A network service of the browser's own is not offered.**

### 5.1 The rules

**LO1. One setting says where a position comes from.** It has two values: a place the person chose, and the system's location service. It is the same in both protection modes ([section 9 of permission prompts](ux/permission-prompts.md#9-the-two-protection-modes) keeps every permission alike in the two; so does this). There is no value for a network service (LN1). The setting is shown from the day its second value is built ([section 10](#10-implementation-issues-to-file), 6); until then there is the place, and nothing to choose between. Whether a site may ask at all stays where it is, in `permissions.location`.

**LO2. The usual value is a place the person chose, and finding it sends nothing.** The browser reads the place from its own settings. No request is made, by the browser or by the system for it, and nothing about Wi-Fi networks, masts or the internet address is looked at. Choosing the place sends nothing either: the list of towns is in the build, and typing into its field asks nobody. This is the whole reason for the choice: the sentence "nothing is sent" can be written, and a test can hold the browser to it (LT2).

**LO3. The same on every system.** The window answers for positions itself, with a `GeolocationDelegate` of its own, on Windows and on Linux alike. With the usual value the engine's own source is never reached, so that the same place gives the same answer everywhere, and so that what [section 3](#3-what-the-browser-does-today) found on Linux cannot happen.

**LO4. No source stands in for another.** With the system's service chosen, a place that is also set is not used when the system gives nothing; with a place chosen, the system is never asked. The question says what will happen, and a silent change of source would make it untrue.

**LO5. An allowing answer holds for the source it was given under.** "Allow this time" and "Always allow" were answers to a question that said where the position would come from. When the setting of LO1 is changed, they are not carried out under the other value: for asking, the site is as a site with no answer, and is asked again, with the other line. A page that is watching when the setting is changed is told nothing more, as after "Stop". There is still one answer for a site and a kind: an answer given now takes the place of the one that was waiting, whatever that was, and "Remove" removes whichever is there. An answer that nothing has taken the place of is not deleted, and holds again if the setting is changed back; [the specification of settings](ux/settings.md#71-the-rules) promises that putting all settings back leaves "your answers to sites" untouched (its rule ER7), and this keeps the answers, though after it the sites that were allowed under the system's service are asked again. "Block" holds under both. How the panel and the list of answers word an answer that is waiting for its source is not settled here: it belongs to the piece of work that builds the second source, with the rules of permission prompts that it changes ([section 10](#10-implementation-issues-to-file), 6). Until then there is one source, and nothing has to be recorded.

**LP1. A place is a name and a point, kept in the profile.** There is one place, for every site: the browser has one answer to the question of where this computer is. It is a setting ([section 8](#8-settings-this-needs)), and it leaves the computer only as LP3 says.

**LP2. A place is given in Settings, in one of two ways.** As a town picked from a list that is in the build, found by typing the beginning of its name; a name that is typed and not picked chooses nothing, and no two rows of the list read alike. Or as coordinates typed in: two numbers with a dot for the decimals, the latitude first, and between them a comma and a space, or spaces alone. Anything else is refused whole, with a line that shows the form; nothing is guessed from a half-readable entry. A comma for the decimals is refused, because "61,5" could be 61.5 or the two numbers 61 and 5; for the same reason a comma with no space after it is refused. A number that is beyond 90 or 180 by anything at all is refused, with a line that says where the two numbers lie. No more than three decimals are kept: what is typed beyond them is rounded away, a 5 in the fourth place going away from nought, and the place is shown, and told, as it is kept. These are judgements, and they cost something: people who write decimals with a comma have to write a dot here, and coordinates copied from a page that writes a true minus sign, or a space that is not the ordinary one, are refused until they are typed again ([section 5.4](#54-what-may-be-typed)).

**LP3. A site that is allowed is told the point and how accurate it is, and nothing else.** Not the name, no height, no direction, no speed. A page that asks once is told once. A page that asks to be told of every change is told when it starts to watch, and again each time the place is changed or removed: at once if the page is on screen, and otherwise when it is on screen again. While it is not on screen it is told nothing, which is the engine's rule and the standard's ([section 3](#3-what-the-browser-does-today)); "not on screen" is a tab that is behind, and also a tab that shows Settings for the moment, since Settings opens in the tab that is in front. The point is told as the list has it or as it is kept: everybody who chose the same town gives the same point. One thing is not in the window's hands: a page that says an older position will do can be given, by the engine, the one it was told before.

**LP4. The browser claims no more than was given.** A town from the list is told as accurate to 10 km. Typed coordinates are as accurate as their last decimal that is kept: half a step of that decimal, both ways, as a distance on the ground, taken from the coarser of the two numbers, and never closer than 100 m. So "61.5, 23.76" is accurate to 7872 m and "61.498, 23.761" to 100 m. The figures (10 km, half a step, 100 m, three decimals) are judgements. A place says where a computer usually is, not where it was measured to be, and the least figure says so.

**LP5. With no place, nothing is told, and nothing is guessed.** A site that is allowed gets the answer that no position is available. The browser does not work a place out from the time zone, the language, the keyboard or the internet address: each would tell a site something that the person did not choose to tell.

**LP6. Private windows use the same place.** The place is a setting, and "Settings are the same in every window" ([rule EL8 of settings](ux/settings.md#32-the-rules)). The answers stay apart, as [rule PA9 of permission prompts](ux/permission-prompts.md#41-the-rules) has it: a site has to be allowed again in a private window. A site that is allowed in both is told the same point in both, as it would be by any source that told the truth.

### 5.2 Why this one

1. **The words can be exact, and tested.** PQ3 asks that it be "known and stated" what finding a position sends. For a place the statement is one word, nothing, and it is the same in the question, in Settings and in the privacy notice. For the system's service the statement is somebody else's ([section 4.1](#41-the-systems-location-service)), differs by system, and on Linux cannot name the recipient.
2. **It is the same on Windows and on Linux, now.** The engine has no source on Windows, and its source on Linux is the one whose recipient cannot be named.
3. **It adds no request.** The three own requests stay three ([rule UR1 of own requests](own-requests.md#4-the-rules-about-the-list)), and no request of the system's is added to [its section 3.6](own-requests.md#36-requests-the-system-makes-for-the-browser).
4. **Its words name nobody.** [Rule PX3 of permission prompts](ux/permission-prompts.md#13-every-word) keeps the names of companies and products out of the question. A sentence that says to whom Windows sends something cannot keep that rule ([section 9](#9-for-the-owner), note 4).
5. **The person sees what the site will get before they answer.** The question shows the place (LQ1). The two questions recorded in [observations.md](ux/observations.md) do not say what will be found: Firefox's read "Allow permission.site to access your location?" and Brave's "permission.site is asking you to: Know your location" (seen).
6. **On the computers this browser is for first, less is lost than it seems.** Windows is the first platform. For a desktop computer Microsoft itself recommends setting a place, for when nothing more exact can be found.[2] Such a computer has, as a rule, no satellite receiver and no mobile modem (an assumption), which leaves the Wi-Fi networks and the internet address of Microsoft's list,[2] and the second is what a site can estimate without asking.[6] This is a judgement about desktops; for a laptop that travels it does not hold, and LS1 is for that.

### 5.3 What a site is told

From the model. The towns and their figures are for the example and are not taken from a list.

| # | The setting | The system | A site that is allowed is told | What left the computer to find it |
| --- | --- | --- | --- | --- |
| 1 | A place: Tampere, Finland | Any | latitude 61.4978, longitude 23.761, accurate to 10000 m; no height, direction or speed | Nothing |
| 2 | A place: 61.498, 23.761 | Any | latitude 61.498, longitude 23.761, accurate to 100 m; no height, direction or speed | Nothing |
| 3 | A place: -33.9, 18.42 | Any | latitude -33.9, longitude 18.42, accurate to 7872 m; no height, direction or speed | Nothing |
| 4 | A place: 61, 24 | Any | latitude 61, longitude 24, accurate to 78716 m; no height, direction or speed | Nothing |
| 5 | A place: none chosen | Any | that no position is available (no place has been chosen) | Nothing |
| 6 | The system's service | Windows, its location service on, no Microsoft account | what the system answers | Microsoft says that the computer sends location information, nearby Wi-Fi networks and routers, mobile masts and the internet address to Microsoft |
| 7 | The system's service | Windows, its location service on, signed in with a Microsoft account | what the system answers | Microsoft says that the computer sends location information, nearby Wi-Fi networks and routers, mobile masts and the internet address to Microsoft; Microsoft says that the last known location is saved to the cloud, for the Microsoft account that the person is signed in with |
| 8 | The system's service; a place is also set (Tampere, Finland) | Windows, which does not let this program use the location | that no position is available (Windows does not let this program use the location) | Nothing |
| 9 | The system's service | Linux, GeoClue running | what the system answers | GeoClue may ask one or more services on the internet, which the computer's set-up names |

Rows 1 to 5 are the same on every system (LO3). The model works 54,087 places out (none; six towns, one in each quarter of the world, one on the equator and one on the line of Greenwich; 54,080 typed ones) on Windows and on Linux, with the system's service on and off and with and without a Microsoft account, 432,696 cases in all. For each it holds what the site is told, who is sent what, the whole question, the label and what the panel says against what this document says, which is written into the checks a second time. Row 8 is LO4.

### 5.4 What may be typed

From the model. The second column is the place as it is kept, shown and told (LP2).

| Typed | Kept, and shown, as | Accurate to |
| --- | --- | --- |
| `61.4978, 23.7610` | `61.498, 23.761` | 100 m |
| `61.4978 23.7610` | `61.498, 23.761` | 100 m |
| `  61.497,  23.761  ` | `61.497, 23.761` | 100 m |
| `61.50, 23.76` | `61.50, 23.76` | 788 m |
| `61.5, 23.76` | `61.5, 23.76` | 7872 m |
| `61.4978, 24` | `61.498, 24` | 78716 m |
| `61 24` | `61, 24` | 78716 m |
| `-33.9249, 18.4241` | `-33.925, 18.424` | 100 m |
| `-12.05, -77.04` | `-12.05, -77.04` | 788 m |
| `64.1, -21.9` | `64.1, -21.9` | 7872 m |
| `061.5, 023.8` | `61.5, 23.8` | 7872 m |
| `-0.0004, -0` | `0.000, 0` | 78716 m |
| `5, -0.0004` | `5, 0.000` | 78716 m |
| `0.0005, -0.0005` | `0.001, -0.001` | 100 m |
| `61.4975, 23.7605` | `61.498, 23.761` | 100 m |
| `90, 180` | `90, 180` | 78716 m |
| `-90.000, -180.0` | `-90.000, -180.0` | 7872 m |
| `89.9995, 179.9995` | `90.000, 180.000` | 100 m |
| `90.1, 0` | Refused: the latitude is beyond 90 |  |
| `90.0004, 0` | Refused: the latitude is beyond 90 |  |
| `0, 180.5` | Refused: the longitude is beyond 180 |  |
| `0, -180.0004` | Refused: the longitude is beyond 180 |  |
| `-91 10` | Refused: the latitude is beyond 90 |  |
| `10 -181` | Refused: the longitude is beyond 180 |  |
| `91, 181` | Refused: the latitude is beyond 90 |  |
| `61,5` | Refused: not two numbers in the form shown |  |
| `61,4978 23,7610` | Refused: not two numbers in the form shown |  |
| `61,5, 23,8` | Refused: not two numbers in the form shown |  |
| `-33,9 18,4` | Refused: not two numbers in the form shown |  |
| `61.4978,23.7610` | Refused: not two numbers in the form shown |  |
| `61.4978 , 23.7610` | Refused: not two numbers in the form shown |  |
| `61.4978; 23.7610` | Refused: not two numbers in the form shown |  |
| `61.4978(tab)23.7610` | Refused: not two numbers in the form shown |  |
| `61.4978,(new line)23.7610` | Refused: not two numbers in the form shown |  |
| `61.4978,(no-break space)23.7610` | Refused: not two numbers in the form shown |  |
| `(minus sign, U+2212)61.4978, 23.7610` | Refused: not two numbers in the form shown |  |
| `61.4978, 23.7610.` | Refused: not two numbers in the form shown |  |
| `61.4978` | Refused: not two numbers in the form shown |  |
| `61.4978, 23.7610, 100` | Refused: not two numbers in the form shown |  |
| `61.4978 N, 23.7610 E` | Refused: not two numbers in the form shown |  |
| `61°29'52" 23°45'40"` | Refused: not two numbers in the form shown |  |
| `Tampere` | Refused: not two numbers in the form shown |  |
| ` ` | Refused: not two numbers in the form shown |  |

Beyond these rows the model puts 54,080 entries together from their pieces (a sign or none, a whole number and one of thirteen endings, for each of the two numbers, and four ways of writing what stands between them) and works out a second time, in whole numbers, what each must be kept as. It refuses 288 more, each for the reason written beside it: twenty-one wrong forms of a number, in the first place and in the second; eighteen wrong things between the two numbers; eighteen wrong things before or after them; and numbers beyond 90 and 180, some by less than a binary fraction can hold. And it reads 36 ways of placing spaces.

### 5.5 A page that watches, and an answer given under another source

From the model. The first table is LP3 for a page that asks to be told of every change, and its last two steps are LO5; the second table is LO5. The model runs the first table, and seven more runs like it, on every one of the eight states of a system.

| # | What happens | The page is told |
| --- | --- | --- |
| 1 | A page starts to watch. The place is Tampere, Finland | latitude 61.4978, longitude 23.761, accurate to 10000 m; no height, direction or speed |
| 2 | Its tab goes behind and comes to the front again | Nothing |
| 3 | The person changes the place to Lima, Peru, in another window, while the tab is behind | Nothing |
| 4 | The tab comes to the front | latitude -12.0464, longitude -77.0428, accurate to 10000 m; no height, direction or speed |
| 5 | It comes to the front once more | Nothing |
| 6 | The person removes the place while the page is on screen | that no position is available (no place has been chosen) |
| 7 | Nothing changes, and the tab comes to the front once more | Nothing |
| 8 | The person chooses Tampere, Finland again, and the page is on screen | latitude 61.4978, longitude 23.761, accurate to 10000 m; no height, direction or speed |
| 9 | The person changes where the location comes from to the system's service | Nothing |
| 10 | The person changes it back | Nothing |

| The answer that is remembered | Given under | The setting now | Is it carried out? |
| --- | --- | --- | --- |
| Always allow | a place | a place | Yes |
| Always allow | a place | the system's service | No: the site is asked again |
| Always allow | the system's service | a place | No: the site is asked again |
| Always allow | the system's service | the system's service | Yes |
| Allow this time | a place | a place | Yes |
| Allow this time | a place | the system's service | No: the site is asked again |
| Allow this time | the system's service | a place | No: the site is asked again |
| Allow this time | the system's service | the system's service | Yes |
| Block | a place | a place | Yes |
| Block | a place | the system's service | Yes |
| Block | the system's service | a place | Yes |
| Block | the system's service | the system's service | Yes |

The mark "Location in use" and its "Stop" are those of [rules PI1 to PI6 of permission prompts](ux/permission-prompts.md#72-the-rules), unchanged: a page that watches is waiting to be told where the person says they are, for as long as it watches, though it hears of it seldom. After "Stop" the watch has ended and the page is told nothing more. While no place is chosen, the mark and the label of LQ3 are both true of such a page; which of them stands where is for the change to permission prompts ([section 10](#10-implementation-issues-to-file), 4).

### 5.6 What it costs

- **Steps more, the first time, and a wrong turn.** A new profile has no place. The first question says so. The way that works is to answer first: allow, press the label "No place chosen", choose a place, go back, and press the site's button again (LQ2, LQ3). A person who goes to Settings first, by the pointer, closes the question on the way, since a click outside a question closes it ([rule PK9 of permission prompts](ux/permission-prompts.md#112-focus)). Back on the page with a place chosen, the site's button then does nothing, because a document whose question was closed cannot bring it up again ([its rule PG6](ux/permission-prompts.md#51-the-rules)); the question is to be had from the site button's panel, "Show the question", or by loading the page again. After the first time the question is as short as any other. This is the largest cost in use, and the first thing to try with people ([section 10](#10-implementation-issues-to-file), 9).
- **A place that is no longer true.** A laptop taken to another town still says the old one. The question shows the place each time it is asked (LQ1). A site with "Always allow" is not asked again, and is told the old place without a word; nothing here prevents that.
- **No position that moves.** A page that follows the person along a road gets one point. The system's service is the choice for that (LS1).
- **A coarse list.** Natural Earth's list of towns "Includes all admin-0 and many admin-1 capitals, major cities and towns, plus a sampling of smaller towns in sparsely inhabited regions."[24] Somebody in a small town chooses a larger one nearby, or types coordinates. GeoNames offers a list by size, "cities15000.zip : all cities with a population > 15000 or capitals (ca 25.000)",[25] under other terms: "This work is licensed under a Creative Commons Attribution 4.0 License".[25] Of its own data Natural Earth says: "No permission is needed to use Natural Earth. Crediting the authors is unnecessary."[23] Which list goes into the build, and on what conditions, was for the team's legal counsel to check before any data was added ([section 9](#9-for-the-owner), note 3). That check is done (16 December 2026, issue #374): the build carries GeoNames' `cities15000` list, under the Creative Commons Attribution 4.0 licence, with its credit on the licence page. The file held 34,294 rows on 16 December 2026 and not about 25,000, and 34,295 on 17 December, when the list was made; the list in the build has 31,721 of them (`preck/shell/data/towns/README.md` says which are left out).
- **Typed coordinates are nearly an address.** A town from the list is shared with everybody who chose it. Coordinates with three decimals are shared with a few streets, and are the same for every site the person allows.
- **What people expect.** Other browsers find the position for them. Whether people accept choosing a place, or take it for a fault, is not known and has to be asked.
- **What sites do with it.** A page may treat a position that is accurate to 10 km differently from one that is accurate to 50 m. No page was tried.

## 6. What the question says

### 6.1 With the usual value

**LQ1. The question shows the place.** Under its first line, which stays as it is, stands one line: "It will be told the place you chose: Tampere, Finland. You can change the place in Settings." The place is shown as it is kept: the town as the list names it, or the coordinates. The line says nothing of sending, because nothing is sent, and names nobody. A typed place is shown with its numbers named, "latitude 61.498, longitude 23.761", since two bare numbers in a sentence do not say which is which. The line shows the place as it is at that moment: when the place is changed while a question is open, in this window or in another, the line changes with it. The question names the page in the address field, and a frame asks as [rule PQ7 and section 15 of permission prompts](ux/permission-prompts.md#32-the-rules) say; nothing differs for the location.

```text
 (S) Use your location?   example.org/guide/start
  +----------------------------------------------------------+
  | example.org wants to know your location.                 |
  | It will be told the place you chose: Tampere, Finland.   |
  | You can change the place in Settings.                    |
  |                                                          |
  | [ Block ]      [ Allow this time ]      [ Always allow ] |
  |                                                          |
  | You can change your answer later, in Site information.   |
  +----------------------------------------------------------+
```

**LQ2. With no place, the question says so, and says what an allowing answer will do.** The three answers are the same three and do what they always do: nothing else is added to the question, and an allowing answer is remembered like any other ([rules PQ1 and PA1 of permission prompts](ux/permission-prompts.md#32-the-rules)). Until a place is chosen, the site is told that no position is available (LP5), which is what the line says. The line begins with "If you allow this" so that the person answers before going to Settings; what happens to one who goes there first is in [section 5.6](#56-what-it-costs).

```text
 (S) Use your location?   example.org/guide/start
  +----------------------------------------------------------+
  | example.org wants to know your location.                 |
  | You have not chosen a place yet. If you allow this, it   |
  | will be told that your location is not known, until you  |
  | choose a place in Settings.                              |
  |                                                          |
  | [ Block ]      [ Allow this time ]      [ Always allow ] |
  |                                                          |
  | You can change your answer later, in Site information.   |
  +----------------------------------------------------------+
```

**LQ3. A label says that a place is missing, and leads to Settings.** When a site that is allowed asks for a position and is told that none is available because no place is chosen, the words "No place chosen" stand beside the site button, where the label "Location blocked" of [rule PA6 of permission prompts](ux/permission-prompts.md#41-the-rules) would stand, for as long as that document is on screen or until a place is chosen. Unlike that label it does not wait for a click on the page: the person has allowed this site, and a site that asks as it loads would otherwise fail with nothing to show for it. It is a third label for a place that holds one ([rule PI8](ux/permission-prompts.md#72-the-rules)); proposed is that a question's label comes first, then a label that says something is blocked, then this one. Pressing it opens Settings at the place, as other buttons open Settings at a row ([section 3.2 of settings](ux/settings.md#32-the-rules)), with the page scrolled so that the row is in view, and the form that opens under it and its list of towns when they open (issue #472, W6); Settings is shown in that tab, and Back shows the page again, with the label gone if a place was chosen. The row for the location in the site button's panel keeps its state and its button, so that the answer can still be removed there, and gains a line under them: "No place chosen", with a button "Choose a place". The same label serves a site that was allowed long ago when the place has since been removed, by the person or by "Put all settings back", which gives the place its usual value, none ([rule ER3 of settings](ux/settings.md#71-the-rules)). When a place is chosen, a page that asked once is not told by itself: the person presses its button again. A page that watches is told when its tab comes to the front (LP3).

```text
 (S) No place chosen   example.org/guide/start
```

**LQ4. The location is offered only when all of this is true.** [Rule PX5 of permission prompts](ux/permission-prompts.md#13-every-word): "A word is shipped only when the browser does what it says." The location joins the kinds that are offered with the last of the pieces of work 1 to 4 of [section 10](#10-implementation-issues-to-file), when the window answers for positions (LO3), keeps a place (LP1) and shows these lines, and not before. The location is offered since issue #375.

**Considered, and not recommended: choosing the place inside the question.** An allowing answer with no place could turn the question's panel into a field for a town. It would save the trip to Settings. It would also break five rules of permission prompts that hold for every other kind: that a kind differs from another "only in its words" (PQ1); that there is "no fourth button", where this panel would need a way to cancel (PA1); that "Allow this time" "writes nothing", where here it would write the place ([its rule PM3](ux/permission-prompts.md#92-the-rules)); that three closings stop a host from asking (PG7), where a person who cancelled three times had meant to allow; and that a click on the page closes the question (PK9), where it would throw away what was being typed. What is recommended has a wrong turn of its own, the one of [section 5.6](#56-what-it-costs), and it comes from two of the same rules, PK9 and PG6. If the usability test shows that people do not get from the question to Settings and back, this is the alternative to look at again, with those five rules in hand.

The drawings are made by the model from the strings of section 6.2, so the words there are the words here. `(S)` is the site button, as in the drawings of permission prompts.

### 6.2 Every word

Twenty-five strings. The first two are the window's already, and the model compares them with the window's text module. The words are proposals. Those marked LS are for the system's service and wait for [section 6.3](#63-with-the-systems-service), and so do the three that name the setting of LO1 and its values (`set_source_name`, `set_source_place`, `set_source_system`); the names of the settings, and the words that stand in Settings, are proposals for #79; the label and the row of LQ3 are proposals for the change to permission prompts ([section 10](#10-implementation-issues-to-file), 4).

| Name | Text | Where |
| --- | --- | --- |
| `q_label_location` | Use your location? | Unchanged: the label of the question |
| `q_sentence_location` | {host} wants to know your location. | Unchanged: the question, first line |
| `q_more_location_place` | It will be told the place you chose: {place}. You can change the place in Settings. | The question, second line, when a place is set (LQ1) |
| `q_more_location_none` | You have not chosen a place yet. If you allow this, it will be told that your location is not known, until you choose a place in Settings. | The question, second line, when no place is set (LQ2) |
| `no_place_label` | No place chosen | The label beside the site button, and the state in the row of the panel (LQ3); in Settings, where the place's name would stand |
| `no_place_button` | Choose a place | The button of that row; it opens Settings at the place (LQ3) |
| `set_source_name` | Where your location comes from | Settings, the name of the setting |
| `set_source_place` | A place you choose | Settings, the usual value |
| `set_source_system` | This computer's location service | Settings, the other value |
| `set_place_name` | Your place | Settings, the name of the place |
| `set_place_says` | What sites that you allow are told when they ask for your location. Nothing is sent to find it. | Settings, under the name of the place |
| `place_field` | Town, or coordinates | Settings, the name of the field |
| `place_none_found` | No town of that name is in the list. You can type coordinates instead. For example: 61.498, 23.761 | Under the field, when nothing in the list fits |
| `place_bad` | This cannot be read as coordinates. Type the latitude, a comma and a space, then the longitude, with dots for the decimals. For example: 61.498, 23.761 | Under the field, when numbers were typed that cannot be read (LP2) |
| `place_beyond` | The latitude comes first and lies between -90 and 90. The longitude lies between -180 and 180. | Under the field, when a number is beyond those (LP2) |
| `set_leaves_place` | Nothing is sent to find your location. A site you allow is told where the place is, and nothing else. | Settings, what leaves the computer with the usual value |
| `q_more_location_windows` | Windows will be asked where this computer is. Microsoft says that while its location service is on, this computer sends location information, nearby Wi-Fi networks and your internet address to Microsoft. | The question, second line, with the system's service on Windows (LS2) |
| `q_more_location_linux` | This computer's location service will be asked where it is. It may ask services on the internet to do that; which ones is set on this computer. | The same on Linux (LS2) |
| `set_leaves_windows` | The browser sends nothing itself. Windows finds the position. Microsoft says that while its location service is on, this computer sends location information, nearby Wi-Fi networks and routers, mobile masts and your internet address to Microsoft, after removing what identifies you or the computer, and that this may be shared with the providers of location services that Microsoft works with. Microsoft also says that when a program uses the location and you are signed in with a Microsoft account, your last known location is saved to the cloud. | Settings, what leaves the computer with the system's service on Windows (LS2) |
| `set_leaves_linux` | The browser sends nothing itself. This computer's location service finds the position. It may ask one or more services on the internet to do that; which ones is set on this computer, not in the browser. | The same on Linux (LS2) |
| `sys_refused` | {system} does not let this program use the location. | The panel, when the system refuses (LS4) |
| `sys_open_settings` | Open Windows settings | The button beside it, on Windows (LS4) |
| `sys_nothing` | {system} found no position. | The panel, when the system's service is on and finds nothing (LS4); `{system}` is as in `sys_refused`. Added in issue #376 |
| `set_source_says` | Decides where the position comes from that sites you allow are told: the place you chose, or this computer's location service, which finds it. | Settings, the sentence under the name of the setting of LO1; it names nobody. Added in issue #376 |
| `answer_under_system` | (with this computer's location service) | The list of answers in Settings, after a lasting allowance that was given while the position came from the system's service (LO5). Added in issue #376 |

The model holds each second line of the question, the label and the two buttons against the words written into its checks, and fails if a line of the usual value speaks of sending or names somebody else; if the line for Windows does not give what is sent as what Microsoft says, names a thing that the words in Settings do not, or leaves out the location itself or the recipient; if the words in Settings for Windows lack one of eleven phrases, the Microsoft account among them; if a line for Linux names Wi-Fi networks, masts or another system, or speaks of what is sent; if an example under the field cannot be typed as it stands; if a drawing differs by a word, a row or their order from the question it draws; and if any string calls something safe, trusted, best or recommended. Every other word of the table is held only by the comparison of what the model prints with what it printed before, which says that a word changed and not whether it should have.

### 6.3 With the system's service

**LS1. The system's service is a choice, off until the person turns it on.** It is the second value of the setting of LO1. Beside it in Settings stand the words that say what it sends (`set_leaves_windows`, `set_leaves_linux`), so that the choice is made with them in view. Sites that were allowed under a place are asked again (LO5).

**LS2. Its words say who is sent what, for the system the browser runs on.** On Windows, the question's second line is in the drawing below. It says that Windows will be asked, not that it will find anything, since Windows may refuse. It gives what is sent as what Microsoft says, because the browser knows it from Microsoft's page and from nowhere else. And it says less than Settings does, and nothing that Settings does not: location information, Wi-Fi networks and the internet address, to Microsoft, while Windows' location service is on. The words in Settings add routers and masts, that the data goes after what identifies the person or the computer has been removed, that it may be shared with the providers of location services that Microsoft works with, and what a Microsoft account adds, all as what Microsoft says. Each is quoted in [section 4.1](#41-the-systems-location-service), and the words must not say more than it. On Linux the sentence cannot name a recipient or what is sent, and says only this: services on the internet may be asked, and which ones is set on the computer.

```text
 (S) Use your location?   example.org/guide/start
  +----------------------------------------------------------+
  | example.org wants to know your location.                 |
  | Windows will be asked where this computer is. Microsoft  |
  | says that while its location service is on, this         |
  | computer sends location information, nearby Wi-Fi        |
  | networks and your internet address to Microsoft.         |
  |                                                          |
  | [ Block ]      [ Allow this time ]      [ Always allow ] |
  |                                                          |
  | You can change your answer later, in Site information.   |
  +----------------------------------------------------------+
```

**LS3. The browser asks the system, and does nothing of its own.** It does not look at Wi-Fi networks itself, which Microsoft encourages programs not to do "unless strictly necessary".[3] It makes no request of its own. It asks the system only when a site that is allowed under this source asks for a position: not when the browser starts, not when the setting is changed, and not to see whether it would work. By LO5 such a site was allowed by an answer given under this source, so the first time the system is asked follows an allowing answer.

**LS4. When the system refuses, the site is told that no position is available, and the person is told why.** The site button's panel says "Windows does not let this program use the location.", with a button, "Open Windows settings", that opens Windows' settings at the page Microsoft names.[3] On Linux the sentence begins "This computer's location service", and there is no button, since there is no one place to open. Nothing stands in (LO4), and nothing is sent.

On Windows the person may also meet a question of Windows' own ([section 4.1](#41-the-systems-location-service)). The browser cannot word it or prevent it; LS3 makes it come when the person has just allowed a site, which is when it can be understood. On Linux a question may come from the desktop: GeoClue asks an agent whether a program may have the location, unless the computer's set-up lists the program, and the manual page has browsers in mind there: "Having an entry here for an application with allowed=true means that geoclue will not ask agent to authorize the application."[19] Two things had no words when this was written, and belong to the piece of work that builds this source: what the panel says when the system's service is on and finds nothing, which is `sys_nothing` since issue #376 ("{system} found no position.", with the same two names as `sys_refused`), and what it says while such a question of the system's is open, which still has none: the window cannot see that question, and says nothing of it.

### 6.4 Not offered

**LN1. The browser asks no network location service itself, and no service for a position from the internet address.** Neither is a value of the setting. **[owner]:** either would make the browser send what identifies the Wi-Fi networks round the person, or show its internet address, to a provider that the makers chose; would be a fourth own request, to a host that is not the makers'; and needs an agreement with the provider (Google[13][14]) or its leave on terms that the browser's own requests do not meet today (beaconDB asks for the program's name in each request;[18] ip-api.com allows no commercial use and no encryption without payment[20][21]). The recommendation of this document is not to do it. If the owner wants it, it is a change to [the specification of own requests](own-requests.md) first, by its rule UR4.

**LN2. The browser gives nothing to such a service either.** It reports no Wi-Fi network and no mast to anybody's database.

## 7. Tests

**LT1. The tables as unit tests.** Sections 5.3, 5.4 and 5.5 and the strings of 6.2 become tests of the window's code, as [section 14.1 of permission prompts](ux/permission-prompts.md#141-pt1-the-tables-of-this-document-as-unit-tests) did for its tables. When they exist, the model is deleted.

**LT2. Nothing is sent.** In the window's self-check, with a test page from the repository, served by the test's own server on `127.0.0.1`, that asks for the location after a click. First a place is chosen in Settings, by typing the beginning of a town's name and picking it; then the page is allowed. From the first key in the field until the page has its answer, the test's server is the only host that receives anything. On Linux and on Windows the engine's own source is not reached: the test supplies a stand-in for it that fails the test when it is called.

**LT3. The place is what the page gets.** The page writes into its title what it was given. For a town from the list and for typed coordinates: the latitude, longitude and accuracy of section 5.3, and no height, direction or speed. The question that was shown held the name of the place. In a private window, after the site is allowed there, the page is given the same (LP6).

**LT4. No place.** With none set: the question holds the line of LQ2; after "Allow this time" the page has the answer that no position is available, and the label of LQ3 stands beside the site button; pressing it opens Settings at the place, in that tab; after a place is chosen, Back shows the page again and the label is gone; the page asks again after a click and has the place, with no second question. And the wrong turn of section 5.6: the question closed by a click on the toolbar, a place chosen, and the question had again from the panel.

**LT5. A page that watches.** The first eight steps of section 5.5, with a second tab to bring to the front, and once more with Settings shown in the page's own tab and left by Back.

**LT6. The system's service,** when it is built: with a stand-in for the system's service that the test supplies. A refusal gives the page the answer that no position is available although a place is set (LO4); nothing is asked of the stand-in before a site is allowed under this source (LS3); a site with "Always allow" from before the setting was changed is asked again (LO5). **Built in issue #376** as `preck-shell --check-system-location` (`preck/shell/src/check_system_location.rs`) and `cargo test -p preck-shell --test location_system_page`: besides the three above it checks that a service that finds nothing and a refusal are told apart for the panel (LS4), that an answer holds again when the setting is changed back, that "Always allow" is kept with its source, that a page that watches is told what the service says and nothing more after the setting is changed, that a page that watches and is left for another page of the tab keeps no watch and the stand-in is not asked again for it, and that with the usual value the stand-in is never asked, for a request or for a watch (LT2). On Linux it also puts the engine's own source back, armed with the engine's test position so that GeoClue is not asked, to show what the window does with an answer from it. On Windows the check asks the real service once.

**LT7. A release check.** A build in which the location is offered passes LT2 to LT5; the private window of LT3 is tried once private windows exist, which they do not yet. A build in which the system's service can be chosen passes LT6, and its words have been held against Microsoft's page again.

## 8. Settings this needs

| Setting | Values | Usual value | Where a person changes it |
| --- | --- | --- | --- |
| `location.source` | `place`, `system` | `place`, in both protection modes | Settings, Privacy and protection, in the group "What sites may ask for", under "Use your location"; shown once the system's service is built |
| `location.place` | none; or a name, a latitude, a longitude and how it was given (from the list, or typed and kept with so many decimals) | none | The same place |

The names are proposals for #79, which owns how settings are named and stored. For each, [the specification of settings](ux/settings.md) wants to know what leaves the computer because of it: with `place`, nothing to find the position, and the point of the place to each site the person allows (`set_leaves_place`); with `system`, what LS2 says. Both are settings like any other: they are the same in every window (LP6), and "Put all settings back" gives them their usual values (LQ3 says what the person then sees).

## 9. For the owner

**Nothing here needs a decision before the usual value is built.** Two things are the owner's to approve and are kept out of it; four are to know.

1. **[owner] A network location service that the browser asks itself** (Google's, beaconDB, or another). It makes the browser send location data to a third party and needs an agreement or leave ([section 4.2](#42-a-network-location-service-that-the-browser-asks-itself), LN1). Recommended: no.
2. **[owner] A lookup of the internet address by the browser.** The same, for less: the site can estimate as much by itself (section 4.2, point 2). Recommended: no.
3. **The list of towns is somebody else's data.** Section 5.6 quotes what Natural Earth and GeoNames say of their terms. Whether either may go into the build, and on what conditions, was for the team's legal counsel to check before the data was added. The check is done (16 December 2026, issue #374): GeoNames' list `cities15000` (34,294 rows that day, not about 25,000) goes in under the Creative Commons Attribution 4.0 licence, with a part of its own on the licence page; what the pull request that adds the data carries is in `docs/licences.md` and in the comment on that issue. The check is a draft that a qualified lawyer confirms before the first published build. This document makes no statement about it.
4. **The words for the system's service name Windows and Microsoft,** which [rule PX3 of permission prompts](ux/permission-prompts.md#13-every-word) does not allow as it is written. Saying to whom something is sent needs the name. The rule would need an exception for the system and its maker when that choice is built; the usual value needs none. **Built in issue #376:** the exception is written into rule PX3 of permission prompts and rule EX3 of settings. It covers the second line of the question on Windows (`q_more_location_windows`), the words in Settings for Windows (`set_leaves_windows`) and the button "Open Windows settings", and nothing else; a test of the text module fails if another string names either. The words for Linux name neither.
5. **The privacy notice** has to say what happens to a position. The facts, for those who write it (#172): with the usual value the browser sends nothing to find a position, and tells the point of the place the person chose to each site the person allows; with the system's service, the system finds the position and what it sends is its maker's to describe. The words of the notice are not this document's.
6. **The two modes could differ, and are not made to.** User-friendly could start with the system's service. It would make a new profile in that mode send what section 4.1 describes on the first allowed request, and the first-run screen would have to say so. Recommended: alike, as every other permission is.

## 10. Implementation issues to file

None has been filed; the orchestrator files them. They are in the order in which they can be built. 1 to 4 together make the location usable with the usual value; the location is offered with the last of them and not before (LQ4).

1. **The window answers for positions itself.** A `GeolocationDelegate` of the window's own, installed for every page beside `ClipboardGate`. With a place: `request_position` answers as LP3 and LP4 say; `start_watch` answers once, and again when the tab comes to the front after the place has changed; `stop_watch` forgets the watch. With no place: the answer that no position is available (LP5). *Acceptance:* the tables of sections 5.3 and 5.5 as unit tests (LT1); LT2 passes on Linux and on Windows; the engine's `DefaultGeolocationDelegate` is not reached from the window.
2. **The place in Settings.** The setting `location.place` of [section 8](#8-settings-this-needs), with its words of section 6.2, in the specification of settings first and then in the window; the row can be opened from outside, as LQ3 needs. The setting `location.source` and its three strings wait for 6. *Acceptance:* a place can be picked from the list and typed as coordinates; the table of section 5.4 as unit tests; what cannot be read is refused with its line, and a number beyond 90 or 180 with the other; the place is shown as it is kept; the row says what leaves the computer; the setting is found by searching for "location", "place", "gps" and "where i am".
3. **A list of towns in the build.** The data, its size in the package, the search by the beginning of a name, and the names shown. *Acceptance:* the legal counsel's check of the data's terms is done and recorded before the data is added; the licence pages carry what that check asks for; no two rows read alike (a region is added where a name and a country are not enough); typing asks no host (LT2).
4. **The question for the location.** The second line (LQ1, LQ2), the label and the row (LQ3), and `Kind::Location` in `OFFERED`. The specification of permission prompts changes in the same pull request: PQ3 (the location no longer waits), PQ4 (a second line for three kinds), the table of its section 3.3, PA6 and PI8 (a second label, and its place in the order), the rows of its section 8.2, PL2 (a line under the state of a row), the strings of its section 13, what a screen reader is told of the label, the row "The location" of its section 15, note 5 of its section 17 and the second point of its section 19; and `docs/shell.md`, "What is not there". To decide there as well: what becomes of an open question, of "Allow this time" and of a watch when Settings is shown in the page's own tab and left by Back (its rules PQ9 and PA4 speak of another tab and of another host, not of the browser's own page; this document needs "Allow this time" to last through it); the order of the three labels and the narrow form of the new one (PI8); and whether a watch that stays open counts as use on each day, for the eight weeks of its rule PU3, since a place that does not change gives a watching page nothing new. *Acceptance:* LT3, LT4 and LT5 pass; the mark "Location in use" and "Stop" hold for a position that the window gives; the comment above `OFFERED` no longer says that offering the location is a change to the list alone. **Done in issue #375**, with these answers to what the item leaves open. *An open question, "Allow this time" and a watch when Settings is shown in the page's own tab and left by Back:* a page of the window's own that stands in front of the page (Settings, the report, the downloads, the bookmarks, the history) leaves the same document behind it. The question stays open, hidden, and is there again when the page is shown (its half second starts again, rule PQ10); "Allow this time" lasts; a watch goes on and is told what it missed (LP3). A press on the toolbar still closes a question that is open, as rule PK9 says, so the wrong turn of section 5.6 is as described; rules PQ9 and PA4 are about another document, another tab or another host, and none of those is Settings. *The order of the three labels and the narrow form of the new one:* the question's label first, then a label that says something is blocked, then "No place chosen"; there is room for one of them beside the site button. In the narrow form it is "No place", given up second, after the question's label and "Blocked" (PI8). *A watch that stays open and the eight weeks:* it counts as use on each day that it is open and a place is chosen, as an open page does for notifications (PU3), so an allowance of a site that is kept open is not taken back; with no place chosen the page is given nothing, and nothing counts. The mark "Location in use" and "Stop" are not built (nothing tells the window that a page began or ended a use, rule PX5 of permission prompts), and so are not part of what this pull request ships; item 4 leaves them for the issue that builds the mark, for every kind.
5. **The specification of own requests** says what is true: the row for the person's position in its section 3.6 (the feature is on in the window; with the usual value nobody is asked; with the system's service, the system), and a fact for the privacy notice in its section 11.1. A change to a document. **Done in issue #375:** the row, and fact N15.
6. **The system's service on Windows, as a choice.** After 1 to 4. `Windows.Devices.Geolocation` through the library `windows`; the system asked only as LS3 says; a refusal handled as LS4 says; no use of Windows' Wi-Fi interfaces; the setting `location.source` and its strings; the answers that are remembered record the source they were given under (LO5), which is a change to the list of answers in section 16 of permission prompts and to its rules PQ2, PA2, PA8 and PL2, and to what the list of answers in Settings shows; the question before "Put all settings back" says that sites allowed under this source will be asked again; words for a system's service that finds nothing (LS4). *Acceptance:* LT6 passes; the words of section 6.2 have been held against Microsoft's page on the day of the pull request; rule PX3 has its exception ([section 9](#9-for-the-owner), note 4); the facts of note 5 have gone to the writers of the privacy notice. **Done in issue #376**, with these answers to what the item leaves open. *The setting* `location.source` is a choice in Privacy and protection, under "Your place", shown on Windows and on Linux and on no other system; its usual value is the place, in both modes, and "Put all settings back" puts it back, with a line in the question that says that sites allowed under the system's service will be asked again (`RESET_WARN_SOURCE`). *The service:* `Windows.Devices.Geolocation` through the library `windows` (`preck/shell/src/engine/windows_location.rs`): `RequestAccessAsync` first, then one position from `Geolocator`, from a thread of its own, asked only when a page that is allowed under the source asks (a request, or a page that starts to watch; LS3); a page that watches is asked again every fifteen seconds while its document is the one in its tab, a judgement; a new document in the tab (a page left for another) ends the watch at once, because the engine keeps the old document in the tab's history and says that its page has gone only when it is dropped from there, and a watch that went on would ask Windows (and GeoClue) for a page that nobody can see. Nothing else of Windows is used: no Wi-Fi interface, no scan. *A refusal* (`RequestAccessAsync` says that access is not allowed, or Windows answers "access denied") and *a service that finds nothing* give the page the answer that no position is available, although a place is set (LO4), and the panel says why under the row of the location, with a button that opens Windows' settings at the page of the location for a refusal (LS4; `sys_refused`, `sys_nothing`, `sys_open_settings`). *The answers that are remembered* record the source for "Always allow" and for "Allow this time" of the location; "Block" records none and holds under both (LO5). An answer given under the other source is not carried out and is not shown as a row (the site is as one with no answer), is not deleted, and holds again if the setting is changed back; an answer given now takes the place of the one that was waiting. The list of answers in Settings says "(with this computer's location service)" after such a line, and the file keeps `"source": "system"` with it. *A page that is open when the setting is changed* is told nothing more, and its next request reaches the window again. *What a page is told of the system's answer* is the point and its accuracy, and nothing else (LP3): the height, the direction and the speed that Windows or GeoClue may give are dropped by the window. The exception to PX3 is written into [the specification of permission prompts](ux/permission-prompts.md#13-every-word) and [that of settings](ux/settings.md#12-every-word); the facts for the privacy notice are fact N15 of [the specification of own requests](own-requests.md#111-the-facts), which now says what the system's service does. What no check could show is in [section 11](#11-assumptions-and-limits).
7. **The system's service on Linux, as a choice.** After 6. GeoClue reached through the window's delegate, with the words of LS2 for Linux. *Acceptance:* LT6 passes with a stand-in; with the usual value LT2 still passes. **Done in issue #376.** The window's delegate (`LocationGate`) passes the request to the engine's own delegate for GeoClue only when the person chose the system's service and a site that is allowed under it asks (LS3), and looks at the answer first: the engine's `PositionRequest::map_result` and `PositionWatch::map_results` (`components/servo/geolocation_delegate.rs`) let the window see it and say it in its own words. A refusal (GeoClue's "permission denied") and any other failure give the page the answer that no position is available (LO4, LS4), and the panel says so with the sentence that begins "This computer's location service" and no button; what GeoClue answers is told as the point and its accuracy (LP3). The question and Settings use the words for Linux of LS2, which name no recipient. With the usual value the engine's own delegate is never reached: LT2 still passes, and the stand-in of the check is the proof for the system's service.
8. **Small corrections in the code.** The comments on `GeolocationPositionData::accuracy` and `altitude_accuracy` (95% where the W3C's document says 68%[1]), and the comment above `OFFERED` if 4 has not yet changed it.
9. **For #81, the usability test.** Its task "let a site use the location once" now includes choosing a place. To find out: whether people get from the question to Settings and back, and how long it takes them; whether they expected the computer to find the place by itself, and what they make of it not doing so; whether the line that shows the place is read; whether the label "No place chosen" is noticed; whether a place that is no longer true is noticed, with "Always allow" and without.
10. **Later: a place picked on a map** that is drawn from data in the build, with nothing fetched ([section 4.3](#43-a-place-the-person-chooses)). Not needed for the first version.

## 11. Assumptions and limits

- **Nothing here is built, and nobody has used it.** The tables of sections 4.4, 5.3, 5.4, 5.5 and 6.2 and the four drawings come from a model in another language than the browser's ([location/model](location/model/README.md)). The model is larger than a throwaway should be, because two readers broke it twice; LT1 exists to replace it.
- **The engine's code was read, not run** ([section 3](#3-what-the-browser-does-today)), and only the files named.
- **No system's service was observed.** What Windows sends is Microsoft's statement,[2] not a measurement. The pages read do not say whether each request for a position sends something, nor for how long Microsoft keeps what it is sent; Microsoft's privacy statement was not read. Neither of Windows' own questions was seen. No program was run on Windows for this document.
- **GeoClue was read from one distribution's manual page** for one version.[19] Its own repository answers a fetch with a check that the reader is a person, which was not got round. What a given computer's GeoClue asks, and of whom, was not looked at, and what GeoClue puts into a request was not read from its code: the words for Linux say "may ask" for that reason.
- **Providers' terms were read from the pages cited, not from their contracts.** Google's terms of service and its privacy policy were not read; nothing is said here about what Google keeps. This document makes no statement of law about any provider's terms or any data's licence.
- **What other browsers do** is from their makers' pages and, for Firefox and LibreWolf, from one file each of their code and settings, as those stood on 16 December 2026. No browser was run. The file of Firefox's code shows starting values, not behaviour.
- **Dates of the sources.** [1] is the W3C's draft of 18 November 2026. [15] is from 13 March 2024, and says what Mozilla then planned. [3] says of itself that it was last updated on 30 May 2025, and is written in the future tense. [10] says that it was last updated on 23 September 2026; [12] on 15 December 2026, [13] and [14] on 14 December 2026. [7] gives 6/9/26 as the day it was last updated, which is taken here as 9 June 2026. The manual page [19] gives 20 September 2026 for its source. The others carry no date that was noted, and say what they said on 16 December 2026.
- **Judgements, not findings:** the usual value itself; the figures of LP4; the forms that are read and refused, and the three decimals (LP2); that there is one place for every site (LP1); that the name of the place is not told (LP3); that nothing is guessed (LP5); that an allowing answer holds for one source (LO5); that the place is chosen in Settings and not in the question (LQ3); that the label of LQ3 needs no click; point 6 of section 5.2; every word of section 6.2.
- **Readers and their programs went through this document twice, and the rules changed after each round.** From the first: the place is chosen in Settings, LO5, LP6, the three decimals and the form of what is typed. From the second: the wrong turn of section 5.6, the label without a click, the row that keeps its button, one answer for a site and a kind in LO5, the words for Windows given as what Microsoft says, the rounding of a 5, and that the setting of LO1 waits for its second value. What was changed after the second round has been read by nobody but its writer. The model was broken on purpose by a reader in each round, and [its README](location/model/README.md) says with what result.
- **What happens when Settings is shown in the page's own tab** was read in the window's code (`show_settings` in `preck/shell/src/app/settings_page.rs` puts Settings into the tab that is in front), and tried for the place in issue #373 (`preck-shell --check-place`, [docs/checks.md](../checks.md)): the page stays behind Settings, a page that watches is told nothing while Settings is in front of it, and is told the place when it is on screen again. One finding: Back did not leave Settings in a tab that had no earlier page (it asked the engine to go back, and there was nothing to go back to), so a person could not return to the page by Back, which rule LQ3 needs; since issue #373 Back leaves Settings for the page that is behind it, and the engine is asked for nothing. What becomes of an open question and of "Allow this time" there is still for the question's own change (#375, [section 10](#10-implementation-issues-to-file), 4).
- **What the engine does with a page that is behind** was found when the window's own delegate was built (issue #372), and is not what section 3 says. The engine's rule that a page that watches is sent nothing while its document is not visible does not hold for a tab that is behind: the engine fixes the visibility state of every document at "visible" (`visibility_state` in `components/script/dom/document/document.rs`, with a comment that says why), and hiding a page only takes it out of what is painted. So the window holds a position back itself, for a tab that is behind and for a tab that shows one of the window's own pages in front of the page (`Engine::set_covered_of`), so that what LP3 says a page is told is true; only the words "which is the engine's rule" in LP3 are not. The second table of section 5.5 and the last two steps of its first table (LO5) are built with the system's service (issue #376): the second table is held by the rules of `permission/world.rs` and the check LT6.
- **What the system's service was held to, and what no check could show (issue #376).** The words for Windows were held against Microsoft's pages on 18 December 2026: every sentence of section 4.1 that they rest on was found, word for word, on the page that is cited for it ([2], [3], [4], [5]), by reading the page's text in a browser. The service on Windows was compiled and run only on GitHub's Windows runner, which has no location service that is on: the check asks it once and expects a refusal or no position, and nothing else of it was seen. No program was run on a Windows computer with the location service on, so what Windows answers when it is on, whether and how it asks the person a question of its own the first time (rule LS4), what the position looks like (its accuracy, its height) and how long it takes were not seen, and nor was the button that opens Windows' settings. GeoClue was not run at all: its answers were stood in for by the engine's test position, and a refusal by GeoClue was not seen; that "permission denied" is what it says for a refusal is read from the engine's code (`components/servo/geoclue.rs`, `convert_error`). The stand-in, and the interval of fifteen seconds at which a watching page is told what the service says now, are judgements.
- **The made-up values** are the host `example.org`, its address, and the figures given for Tampere, Reykjavik, Cape Town and Lima, which are rounded and not taken from a list.

## Sources

Read on 16 December 2026. Under each source are the sentences that this document relies on, as they stood on the page. Each was compared with the page's text by a program.

<!-- sources: generated from the ledger -->

- [1] https://www.w3.org/TR/geolocation — W3C: Geolocation (Candidate Recommendation Draft, 18 November 2026)
  - "Common sources of location information include Global Positioning System (GPS) and location inferred from network signals such as IP address, RFID, WiFi and Bluetooth MAC addresses, and GSM/CDMA cell IDs, as well as user input."
  - "The API itself is agnostic of the underlying location information sources, and no guarantee is given that the API returns the device's actual location."
  - "A non-negative double that represents the accuracy value indicating the 68% confidence level in meters (1 standard deviation)."
- [2] https://support.microsoft.com/en-us/windows/windows-location-service-and-privacy-3a8eee0a-5b0b-dc07-eede-2a5ca1c49088 — Microsoft Support: Windows location service and privacy
  - "When location services are turned on, it will use a combination of global positioning service (GPS), nearby wireless access points and routers, cell towers, IP address, or default location to determine your device’s location."
  - "If location services is turned on, your device sends location information along with nearby wireless access points, routers, cellular towers, and IP address to Microsoft after removing any data identifying the person or device from which it was collected."
  - "This de-identified location information is used to improve Microsoft location services and may be shared with our location service provider partners, currently HERE and Skyhook, to improve the location services of the provider."
  - "When location services are turned off, Windows and apps will not have access to device location, and some apps may not be able to access information about Wi-Fi networks."
  - "If users turn off Let apps access your location, no apps are given location information."
  - "Desktop apps are a specific type of app that do not support per-app control over precise location access."
  - "If an app or feature accesses the device's location and you are signed in with your Microsoft account, your last-known location information is also saved to the cloud."
  - "If you're an administrator on the device, you can use the Location services setting to control whether the location service can be used on this device."
  - "You can set a default location for your device that Windows, apps, and services can use when a more exact location can't be detected using GPS or other methods. This is highly recommended for devices that do not have Wi-Fi and for desktop computers."
  - "Select a point on the map where the device is located or manually type in your address."
  - "Apps can request access to your location even when Location services is turned off. When this happens, a prompt is shown the first time an app requests location on the device."
  - "This setting does not affect app permissions prompts when location services are turned on."
  - "When one or more apps are currently using your device location through the Windows location service, you'll see the location icon in the notification area of your taskbar."
- [3] https://learn.microsoft.com/en-us/windows/win32/nativewifi/wi-fi-access-location-changes — Microsoft Learn: Changes to API behavior for Wi-Fi access and location
  - "That consent to use the Location service is configured in Windows Settings > Privacy & security > Location. It can be set at the device level, the user level, or the individual app level."
  - "If the user hasn't given consent to precise location access, then the first time Windows.Devices.Geolocation.Geolocator.RequestAccessAsync is called, a one-time-per-app system prompt will be displayed."
  - "In short, we encourage you as an app developer to make the following changes to your app's code."
  - "Don't make a Wi-Fi scan call within your app unless strictly necessary."
  - "If you're using a Wi-Fi scan for location purposes, then replace that scan with a Location API call."
  - "You can do that by passing the string "ms-settings:privacy-location" to the Launcher.LaunchUriAsync method."
- [4] https://learn.microsoft.com/en-us/uwp/api/windows.devices.geolocation.geolocator?view=winrt-26100 — Microsoft Learn: Geolocator class
  - "Always call RequestAccessAsync before attempting to access location data."
  - "Gets the location manually entered into the system by the user, to be utilized if no better options exist."
- [5] https://learn.microsoft.com/en-us/uwp/api/windows.devices.geolocation.positionsource?view=winrt-26100 — Microsoft Learn: PositionSource enum
  - "The position was obtained from the user's manually-set location."
  - "The position source reflects the provider currently delivering location data. The system selects a single provider based on availability, cost, accuracy, and reliability, and may switch to a different source if conditions change."
- [6] https://support.microsoft.com/en-us/microsoft-edge/location-and-privacy-in-microsoft-edge-31b5d154-0b1b-90ef-e389-7c7d4ffe7b04 — Microsoft Support: Location and privacy in Microsoft Edge
  - "Windows can use information such as your IP address, nearby Wi-Fi access points, and GPS data, if available, to estimate your precise or imprecise location coordinates and pass this info to Microsoft Edge."
  - "Some websites may estimate your imprecise location using information like your IP address without Microsoft Edge asking your permission."
- [7] https://support.mozilla.org/en-US/kb/does-firefox-share-my-location-websites — Mozilla Support: Does Firefox share my location with websites?
  - "By default, Firefox uses Google Location Services to determine your location by sending:"
  - "your computer’s IP address,"
  - "information about the nearby wireless access points, and"
  - "a random client identifier, which is assigned by Google, that expires every 2 weeks."
  - "The name and location of the website you are visiting are never shared with Google Location Services."
- [8] https://raw.githubusercontent.com/mozilla-firefox/firefox/main/modules/libpref/init/all.js — Firefox's code: modules/libpref/init/all.js, the preferences a build starts with
  - "// Set to false if things are really broken. #ifdef XP_WIN pref("geo.provider.ms-windows-location", true);"
  - "// All the Geolocation preferences are here. // #if !defined(ANDROID) && !defined(XP_WIN) pref("geo.provider.network.url", "https://www.googleapis.com/geolocation/v1/geolocate?key=%GOOGLE_LOCATION_SERVICE_API_KEY%&solution_channel=%OS%");"
- [9] https://support.google.com/chrome/answer/142065?hl=en-GB — Google Chrome Help: Manage your location settings in Chrome
  - "If you allow sites in Chrome to use your location, Chrome sends information to Google Location Services to get an estimate of where you are."
  - "On your Windows or Mac computer, you may get a notification that 'Location is turned off in your Windows (or Mac) system preferences'."
- [10] https://brave.com/privacy/browser — Brave: Browser Privacy Policy
  - "If you grant permission, the website will be sent an approximation of where you are located based on your IP address and information your operating system may provide, for example, the names of nearby WiFi access points."
  - "Your location is not sent to us in this process."
- [11] https://codeberg.org/librewolf/settings/raw/branch/master/librewolf.cfg — LibreWolf's settings: librewolf.cfg
  - "replace google with beacondb as the default geolocation provide and prevent use of OS location services"
- [12] https://developers.google.com/maps/documentation/geolocation/requests-geolocation — Google for Developers: Geolocation request and response
  - "The Google Geolocation API returns a location and accuracy radius based on cell tower and WiFi access point data sent in a POST request."
  - "Specifies whether to fall back to IP geolocation if WiFi and cell tower signals are missing,"
  - "The MAC address of the WiFi node. It's typically called a BSS, BSSID or MAC address."
- [13] https://developers.google.com/maps/documentation/geolocation/usage-and-billing — Google for Developers: Geolocation API usage and billing
  - "To use the Geolocation API, you need to enable billing for your project and include an API key or OAuth token with requests."
- [14] https://developers.google.com/maps/documentation/geolocation/policies — Google for Developers: Policies and attributions for Geolocation API
  - "This document lists requirements for applications developed with the Geolocation API."
  - "Note that use of the Geolocation API is governed by your Agreement with Google."
- [15] https://github.com/mozilla/ichnaea/issues/2065 — Mozilla, on GitHub: Retiring the Mozilla Location Service (13 March 2024)
  - "In 2013, Mozilla launched MLS as an open service to provide geolocation lookups based on publicly observable radio signals."
  - "With no plans to restart the stumbler program or increase investments to MLS we have made the decision to retire the service."
  - "As of today (Mar 13th, 2024) we will stop granting new API access keys."
  - "On June 12th, 2024 third party API keys will be removed and the service will only be available for Mozilla’s use cases."
- [16] https://beacondb.net — beaconDB: public domain wireless geolocation database
  - "please note that beaconDB is experimental and may be inaccurate or unreliable"
  - "if beaconDB can’t estimate your location using wifi, it will fallback to an approximate cell tower location sourced from MLS’ final data dump, or an IP-based estimate as a last resort."
  - "please make sure to set a user agent to identify your client!!"
  - "hosts an endpoint at https://api.beacondb.net/v1/geolocate which is compatible with MLS/Ichnaea’s API."
- [17] https://beacondb.net/privacy — beaconDB: privacy notice
  - "This is a passion project funded by donations."
  - "These logs use NGINX’s default log format, which include your IP address, the date and time, the URL requested and your browser’s user agent. HTTP server logs are automatically deleted after 28 days."
  - "When you request a location estimate using the BeaconDB geolocation API, I do not record any identifying information submitted in the request body, such as what MAC addresses were queried or what location was returned."
- [18] https://codeberg.org/beacondb/beacondb/issues/5 — beaconDB, on Codeberg: issue 5, Using BeaconDB as a default geolocation service
  - "If you'd now like to set BeaconDB as a default all I ask is that clients include some basic debug information."
  - "Instead of using API keys to control access like Mozilla did, BeaconDB expects clients to be pre-configured with a reasonable user agent."
- [19] https://manpages.debian.org/testing/geoclue-2.0/geoclue.5.en.html — Debian's manual pages: geoclue(5), from geoclue 2.8.2
  - "URL to wireless geolocation service compatible with the Ichnaea API"
  - "If not set, defaults to an URL set in the build configuration. If an URL is not set here or in the build configuration, the wifi and 3g sources will be disabled."
  - ""ichnaea": Use the Ichnaea API with the URL from the wifi source."
  - ""gmaps": Use the location determined by Google Maps."
  - "The 3G source uses the wireless geolocation service URL defined in the "wifi" section."
  - "Having an entry here for an application with allowed=true means that geoclue will not ask agent to authorize the application."
  - "This source reads location from "geolocation" file in /etc."
- [20] https://ip-api.com/docs/legal — ip-api.com: Terms and Policies
  - "To protect and rate-limit the API we store the network IP address of your client in memory (RAM) for up to 1 minute."
  - "The use of the API is strictly limited for a non-commercial purpose and in a non-commercial environment."
- [21] https://ip-api.com/docs/api:json — ip-api.com: the JSON endpoint
  - "There is no API key required."
  - "HTTPS is not available on this free endpoint."
- [22] https://db-ip.com/api/free — DB-IP: Free IP geolocation API
  - "It provides a simple IP to country, state and city mapping and is limited to 500 daily requests."
- [23] https://www.naturalearthdata.com/about/terms-of-use — Natural Earth: Terms of Use
  - "All versions of Natural Earth raster + vector map data found on this website are in the public domain."
  - "No permission is needed to use Natural Earth. Crediting the authors is unnecessary."
- [24] https://www.naturalearthdata.com/downloads/10m-cultural-vectors/10m-populated-places — Natural Earth: Populated Places
  - "Includes all admin-0 and many admin-1 capitals, major cities and towns, plus a sampling of smaller towns in sparsely inhabited regions."
- [25] https://download.geonames.org/export/dump/readme.txt — GeoNames: readme of the data for download
  - "This work is licensed under a Creative Commons Attribution 4.0 License"
  - "cities15000.zip : all cities with a population > 15000 or capitals (ca 25.000)"

<!-- sources: end -->

A line added by a trial of issue 566.
