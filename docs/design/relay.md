<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Research note: a relay, so that the makers never see addresses

- **Status:** a research note with a recommendation, until the pull request that adds it is merged. It specifies nothing and changes no rule of another document. Nothing in it has been built or tried
- **Date:** 19 December 2026
- **Issue:** [#223](https://github.com/Preckster/project-sisu/issues/223)
- **Builds on:** [the specification of own requests](own-requests.md), section 8, rules UR2 to UR4, UC1, UC2, UC4, UC7, UL1 to UL4, UV2, UV4, UV5, UO2 and UN3, and its follow-up 12; [the specification of the updater](updater.md), rules VK5 to VK7; [the specification of the blocker's lists](blocker-lists.md), note 3 of its section 12; and [the specification of crash reports](ux/crash-reports.md), rules CH1 and CH5
- **Touches:** #176 (own requests), #221 (the updater), #172 (the privacy notice), #177 (crash reports), and the host, which has no issue yet

The requests that the browser makes on its own say nothing about the copy that asks. The makers' host still sees the internet (IP) address that each one comes from, as every server does. [Section 8.2 of own requests](own-requests.md#82-the-rules) limits what the host may do with an address, and names a relay as "the next step, and not this one": a party between the browser and the host that sees the address and not the request. Issue #223 asks what such a relay would take, who could run it and what it costs. This note answers that, compares five options, and recommends one.

It is a note, and not a specification. It contains no legal text and no reasons of law; what is for the legal counsel is put as questions in [section 9](#9-for-the-owner-and-for-the-legal-counsel). No company and no other project was asked anything for it: what it says of them is taken from pages that they publish. Where something is a judgement of this note and not a finding, the text says so, and [section 11](#11-assumptions-and-limits) collects those places.

## In brief

| Question | Answer |
| --- | --- |
| Can the makers be kept from seeing addresses? | Yes, by having somebody else see them. A relay moves the address to a second organisation; it does not make the address unseen. The two must not be the same organisation, so the makers cannot run the relay themselves ([section 2](#2-what-a-relay-is-and-what-it-cannot-do)). |
| What are the options? | Five: no relay, which is what own requests specifies today; Oblivious HTTP; a tunnel through a forwarding proxy; Tor; and a mirror that somebody else runs ([section 4](#4-the-options)). |
| Which is recommended? | Oblivious HTTP, for all three own requests, with a relay that an organisation independent of the makers runs. Not now: nothing is built until there is a host and the owner has chosen that organisation. Until then rule UL1 stays the protection ([section 8](#8-recommendation)). |
| Why that one? | It is what the companies in this trade sell for an application's own requests to its makers, and one of them sells it to anybody at published prices. It leaves the makers with less than a tunnel does. A tunnel would be less to build, and is the better choice if a partner is found who runs a plain forwarding proxy; as a product it is sold for people's browsing at large, through a sales office ([sections 4](#4-the-options), [6](#6-who-could-run-the-relay) and [8](#8-recommendation)). |
| What would it take? | In the browser, code that seals each request, the receiver's key and a way to replace it. At the makers, a small program beside the host that opens the sealed requests. In the documents, a change to own requests before any code. And an agreement with whoever runs the relay ([section 5](#5-what-oblivious-http-would-take)). |
| What does it cost? | By the one published price list, about 18 to 31 US dollars a month for 1,000 copies in use, 49 to 183 for 10,000 and 386 to 1,731 for 100,000, depending on where in the world the copies are. This is arithmetic, not an offer, and some of its assumptions may be too low. The other companies publish no price. The larger costs are not money: the work, one more thing that updates depend on, and one more party that sees addresses ([section 7](#7-what-it-costs)). |
| What is for the owner? | Three decisions, none of them needed to merge this note: money, a contract with a third party, and whether anybody outside is approached. The legal counsel gets four questions ([section 9](#9-for-the-owner-and-for-the-legal-counsel)). |

## 1. What issue #223 asks for, and where it is

| Issue #223 and its ticket ask for | Where |
| --- | --- |
| What a relay would take | [Section 5](#5-what-oblivious-http-would-take), for the option that is recommended; a column of the table in [section 4](#4-the-options) for the others |
| Who could run the relay | [Section 6](#6-who-could-run-the-relay) |
| What it costs | [Section 7](#7-what-it-costs) |
| A short note with the options and a recommendation | [Sections 4](#4-the-options) and [8](#8-recommendation) |
| No build | Nothing was built or run. [Section 10](#10-proposed-follow-ups) proposes a trial, and does not make it |
| The options compared with sources (the ticket) | Each statement about a standard, a product or another browser has a number that leads to [the sources](#sources), with the sentences relied on |
| Crash reports as well (the ticket) | [Section 3.2](#32-crash-reports-and-reports-of-a-site) |
| What is the owner's decision is marked (the ticket) | [Section 9](#9-for-the-owner-and-for-the-legal-counsel) has the three decisions. Each place elsewhere that leads to one says "Owner's decision" in bold |

## 2. What a relay is, and what it cannot do

| Word | Meaning here |
| --- | --- |
| The three requests | The requests that the browser makes on its own: for the index, for the lists file and for a newer version ([section 3.2 of own requests](own-requests.md#32-the-three-own-requests)) |
| The makers, the host, the door | As in [own requests](own-requests.md#2-words-used-here): whoever builds and publishes the browser; the one computer name that the three requests go to, which does not exist yet; and the one piece of code through which they leave the browser |
| A relay | A server between the browser and the host that somebody else runs |
| The receiver | In Oblivious HTTP, the program at the makers that opens a sealed request. The standard calls it the gateway, or "Oblivious Gateway Resource" |
| GiB | The unit of one price list: 1 GiB is about 1.07 GB |

The browser sends its request to the relay, the relay passes it on, and the host answers by the same road. The relay sees the address that the request comes from. The host sees the relay's address, and not the person's.

Three things follow, whichever kind of relay it is.

1. **The address is moved, and not removed.** Somebody still sees it, with the time. Of the relay in Oblivious HTTP the standard says that it "knows the origin and destination of an Encapsulated Request and Response, yet it does not know the decrypted contents."[1]
2. **It holds only while the two are different organisations.** The standard says: "To achieve the stated privacy goals, the Oblivious Relay Resource cannot be operated by the same entity as the Oblivious Gateway Resource."[1] Mozilla wrote of its own plans that it had to "partner with another independent and trustworthy organization",[2] and Google that its relay "is operated independently by Fastly, meaning that Google doesn’t have access to potential user identifiers (including IP address and User Agent) from the original request."[3] A second server of the makers is therefore no relay. Nor, in this note's judgement, is a server on an account on which the makers could turn on a log of addresses.
3. **The network on the way sees as much as before.** It sees a connection to the relay where it saw one to the host. What a request holds does not change either.

**What the three requests are makes one half of a relay's promise small.** A relay of the standard's kind cannot read what it passes on. Here there is little to read: each request is a constant that anybody can look up in [section 5.1 of own requests](own-requests.md#51-the-three-requests-byte-for-byte), the same from every copy (UC1). In this note's judgement the relay's operator would know nearly as much as the host knows today ([section 3](#3-who-would-see-what)). For this browser the worth of a relay lies in one thing: the address stops at a party that is not the makers. Who that party is matters more than which protocol is spoken.

## 3. Who would see what

The first column of answers is [section 8.1 of own requests](own-requests.md#81-who-learns-what), shortened. The second is this note's reading of the standard,[1] for a relay of the recommended kind.

| Who | As own requests stands | With a relay |
| --- | --- | --- |
| The makers' host | The address, the time, which file, and the shape of the connection, from which a host that looked closely could tell roughly which version asks | The relay's address, the time, which file. Not the person's address, and nothing of the person's connection: the receiver "does not learn the Client's IP address or any other identifying information that might be revealed from the Client at the transport layer".[1] The makers can still count requests (UL2) |
| The relay's operator | There is none | The address, the time, the shape of the connection, and the size of each request and answer. That the copy at this address is this browser, since such a relay passes requests on to one receiver only: the standard has "a one-to-one mapping between Oblivious Relay and Gateway Resources".[1] And, by the sizes, which of the three files was fetched: a relay ends the secure connection from the browser, "so they see message boundaries",[1] and an index of some kilobytes, lists of about 2 MB and a package of about 60 MB are told apart at a glance. The last point is a judgement |
| The two together | | What the host sees today |
| The network on the way, and whoever answers lookups of names | That this address connects to the makers' host, when, and how much is fetched | The same of the relay's name |
| Companies that run machines for either | What the one they work for sees | The same. One operator of relays names six companies whose machines its relays run on ([section 6](#6-who-could-run-the-relay)) |

### 3.1 What a relay could do to a copy

It could refuse to pass requests on, and so hold a copy at the version it has. It could not change an answer: with Oblivious HTTP "the relay can only refuse to forward messages; it cannot inspect or modify the contents of Encapsulated Requests or Responses",[1] and whatever the road, an index is used only if it is signed and a file only if it is the file the index names (UV2, UV5). A copy whose checks keep failing says so after 14 days (UV4). The network on the way has the same power today. What is new is that one organisation would hold it over every copy at once.

### 3.2 Crash reports and reports of a site

Neither is an own request, and neither is sent today: a crash report is a text that the person copies and posts themselves, and no build may have a button that sends one until the specification of crash reports is changed ([its rule CH1](ux/crash-reports.md#91-the-rules)). If such a button comes, its receiver "sees the internet address that a request comes from" (its rule CH5). That is the case in which a relay would matter most, in this note's judgement: a report says something that happened on one person's computer, which the index does not. It is also among the uses that the standard gives as examples: "Telemetry submission: Applications that submit reports about their usage to their developers might use Oblivious HTTP for some types of moderately sensitive data."[1] A report is a short text, so the trouble with large answers ([section 4.1](#41-oblivious-http)) does not arise. If a relay exists by then, the change that CH1 asks for should say whether a report goes through it, and the like change for a report of a site ([rule NW8 of the broken-site flow](ux/broken-site.md#101-the-rules)) too.

## 4. The options

| | Option | How it works | Do the makers see the address? | Who sees it instead | What it adds to the browser | What the makers run | Is a second party needed? |
| --- | --- | --- | --- | --- | --- | --- | --- |
| A | No relay: own requests as it stands | The browser asks the host | Yes. Rule UL1 has the host use it to answer and write it nowhere | Nobody else, but for a company that runs the host's machines, if there is one | Nothing | A host that serves a few files | No |
| B | Oblivious HTTP | The browser seals each request for the makers' receiver and sends it to a relay, which passes it on[1] | No | The relay's operator | Code that seals and opens; the receiver's key, and a way to replace it | The host, and beside it a receiver that opens the requests and holds a private key | Yes. Three companies have such a relay as a product, and one sells it to anybody ([section 6](#6-who-could-run-the-relay)) |
| C | A tunnel | The browser asks a forwarding proxy for a tunnel to the host, and makes its usual secure connection through it[5] | No: they see the proxy's address. They still see the shape of the connection | The proxy's operator, who also sees the host's name | Speaking to a proxy, which rule UC7 asks of the door in any case; and whatever the proxy asks for to let a client in | The host, unchanged | Yes. Two companies have such a proxy as a product, for people's browsing at large; or a partner who runs a plain one |
| D | Tor | The browser carries a Tor client and sends its requests through that network's relays[7] | No | The first relay of the Tor network on the way | A large library, and connections to the Tor network from every copy | The host, unchanged | No agreement with anybody |
| E | A mirror that somebody else runs | The files, signed by the makers, lie on a host of another organisation, and the browser asks that host | No. They see nothing, not even how many requests there were | The mirror's operator, who sees the address and which file | Nothing but another host name | A way to hand each new file to the mirror | Yes. None is known |

A person's own proxy or private network is not among the options. It is theirs to choose, [rule UC7 of own requests](own-requests.md#52-the-rules) already sends the three requests through it, and nothing the makers arrange can take its place or should get in its way.

### 4.1 Oblivious HTTP

It is a standard of January 2024.[1] Two makers of browsers have written that another company runs such a relay for them: Mozilla announced in 2023 that it had engaged "Fastly to operate an OHTTP relay",[2] and Google wrote in 2024 that Chrome's checks of addresses against a list of dangerous sites go through a relay that Fastly runs.[3] Neither page is about a check for updates, and what either browser does today was not looked at. This note found no browser that sends its check for updates through such a relay, and it did not look at every browser. Tor Browser's design of 2018 has a check that "uses Tor to download the file".[4]

The standard names its own price. "Each request requires at least two regular HTTP requests, which could increase latency";[1] for one check a day that does not matter. It also places itself: "Oblivious HTTP is simpler and less costly than more robust systems, like Prio [PRIO] or Tor [DMS2004], which can provide stronger guarantees at higher operational costs."[1]

**Large answers are its weak point here, and less so than a year ago.** A request and its answer are each sealed as one message. The lists file is about 2 MB and the one published build of the window is 61.6 MB ([section 7](#7-what-it-costs)). A variant that seals a message in pieces "allows incremental processing of Oblivious HTTP messages, which is particularly useful for handling large messages or systems that process messages slowly."[17] It is not yet published as a standard: the last draft is of February 2026, and the IETF's page for it gives its state as "RFC Ed Queue", with the editor's status "Awaiting Formatting, Awaiting Reference Checker".[24] One operator says that the variant "works end to end" through its relays.[13] The Rust library named in [section 5](#5-what-oblivious-http-would-take) has it behind a switch that "is disabled by default until it stabilizes", and says that its stream processing is "presently just reading".[18] Whether a package of 60 MB is workable, in one piece or in pieces, has to be tried ([follow-up 4](#10-proposed-follow-ups)).

### 4.2 A tunnel

The standard for HTTP has had it for a long time: "The CONNECT method requests that the recipient establish a tunnel to the destination origin server identified by the request target and, if successful, thereafter restrict its behavior to blind forwarding of data, in both directions, until the tunnel is closed."[5] The standard for Oblivious HTTP names it as the other way, for a client that wants to decide for itself about its connection to the server, by pinning a certificate for instance: "In such cases, alternative technologies such as HTTP CONNECT (Section 9.3.6 of [HTTP]) can be used."[1] One relay program for Oblivious HTTP offers a tunnel beside it, for fetching the receiver's key, in which the relay will "forward packets directly to and from the OHTTP Gateway's TCP socket to negotiate a TLS session between the client and gateway."[16]

For this browser's three requests a tunnel would keep the address from the makers as well as option B does, in this note's judgement, and with a plain forwarding proxy it would cost less to build. The three requests stay as [section 5.1 of own requests](own-requests.md#51-the-three-requests-byte-for-byte) writes them, inside the secure connection. The host stays a host that serves files and holds no key but the one for its certificate (VK5). The size of a file does not matter.

It leaves the makers with more than option B does. The secure connection is made with the host itself, through the tunnel, so the host still sees its shape, from which, as own requests says, a host that looked closely could tell roughly which version of the browser asks. With option B the relay sees that, and the makers do not ([section 3](#3-who-would-see-what)). The other thing that Oblivious HTTP adds, that the receiver cannot tell which requests came from one client, is in this note's judgement already true of requests that are the same from every copy and are each made on a connection of their own (UC1, UC4).

The standard advises that such a proxy be held to known targets: "Proxies that support CONNECT SHOULD restrict its use to a limited set of known ports or a configurable list of safe request targets."[5] Here that would be the one host.

**As a product it is sold for another purpose.** Cloudflare has a "MASQUE-based forward proxy", a "managed proxy service" that proxies "via HTTP CONNECT and CONNECT-UDP methods over HTTP/2 and HTTP/3", so that "Users authenticate to the proxy without revealing which destinations they visit, and destination servers see requests from Cloudflare IP addresses without learning who made them." It "is available as a managed service for Enterprise customers", and its page says to "Authenticate users with Privacy Pass tokens for production deployments", which, in this note's reading, the browser would then have to obtain.[22] Fastly has a product that it calls MASQUE Relay and describes as a component "for general purpose web browsing", and beside it its relay for Oblivious HTTP, which it describes as one "for APIs and other recipients of specially crafted HTTP requests".[23] Cloudflare's page likewise sets its relay for Oblivious HTTP apart as "hiding client IP addresses from application backends".[22] Neither page states a price. This note did not search for such a service beyond these two pages.

### 4.3 Tor

It needs nobody's agreement and no money for a relay, and the Tor Project's client in Rust "is ready for use as a proxy or by developers interested in embedding Tor support in their Rust projects".[7] Its documentation says to "expect a certain amount of breakage between now and us declaring arti-client 1.x",[8] and that a client first "establishes a connection to the Tor network, pulling in necessary state about network consensus as required."[8] Its licence is "MIT OR Apache-2.0".[8]

This note judges it the wrong choice for a browser that is not about Tor, for two reasons. First, every copy would connect to the Tor network on each day it checks, and the Tor Project says of Tor that "by default, it does not prevent somebody watching your Internet traffic from learning that you're using Tor."[6] It names a way to lessen that, "configuring Tor to use a bridge rather than connecting directly to the Tor network",[6] which is one more thing to set up and keep working. A person who chose this browser did not choose to look like a user of Tor to their network. Second, a check that cannot reach the Tor network fails, and a copy that cannot check gets no update. How often a network stops Tor was not looked up for this note.

### 4.4 A mirror that somebody else runs

It can be considered at all only because of how the updater is designed: the host holds no key that signs anything (VK5), an index is used only if it is signed and a file only if it is the file the index names (UV2, UV5), so whoever serves the files can change nothing in them. A mirror is not a relay. One party sees the address and the file together, where a relay splits them. For files that are public and the same for everybody that is close to what a relay's operator knows in any case ([section 3](#3-who-would-see-what)). It would be of no use for a crash report, whose text the mirror's operator could read. The makers would no longer learn how many copies ask (UL2) unless the mirror told them. It needs an organisation that is independent of the makers and willing, and none is known. A network of servers that the makers rent is not such an organisation, in this note's judgement: its logs are the customer's to turn on.

## 5. What Oblivious HTTP would take

Read from the standard and from the specifications named. None of it was tried.

**In the browser**

- **The door seals each request.** The standard has the client encode "the HTTP request in a binary HTTP message" and then seal it for the receiver.[1] The bytes of [section 5.1 of own requests](own-requests.md#51-the-three-requests-byte-for-byte) would no longer be what leaves the computer: what leaves is a request to the relay with a sealed body.
- **A library for it exists in Rust.** It "uses either hpke or NSS for cryptographic primitives",[18] its licence is "MIT OR Apache-2.0",[19] and it has a sample client and a sample server.[18] It was not built or reviewed for this note.
- **The receiver's key, and a way to replace it.** The standard says that "the key configuration MUST be authenticated and have integrity protection",[1] that the receiver "needs to have a plan for replacing keys",[1] and that it "is critical to prevent the use of unique Client configurations, which might be used to track individual Clients".[1] The updater already has a signed statement of keys that every build carries and every copy follows ([its rules VK6 and VK7](updater.md#51-the-rules)). Carrying the receiver's key there would give every copy that has followed the same statements the same key, with no further request. It would not give all copies one key at every moment, which the standard calls "infeasible":[1] a copy that slept through a replacement holds the old key, and what it does then needs a rule. That is a proposal for the updater's document, and not a finding.
- **No request goes round the relay.** If the relay cannot be reached, the check fails, as it does behind a person's own proxy (UC7). A browser that asked the host directly on a bad day would keep the promise only on good days. This is a judgement, and it makes the relay as important to updates as the host is.

**At the makers**

- **A receiver beside the host.** It opens the sealed requests and seals the answers. The library's sample server "acts as both an Oblivious Gateway Resource and a Target Resource".[18] The host would no longer be only a host that serves a few files, and it would hold a second private key beside the one for its certificate, which [rule VK5 of the updater](updater.md#51-the-rules) says is the only key on the host today. In this note's reading, whoever took that key could read requests that are public, and could sign nothing.
- **Or a receiver that a company runs.** One has been on offer since this month: "The client sends encrypted requests to a third-party relay; the relay forwards them to your zone's OHTTP Gateway."[11] It would bring in one more company in front of the host, which would see the requests and not the addresses; rule UL4 has the writers of the notice told of such a company. It costs money and is a second contract: **Owner's decision** ([section 9](#9-for-the-owner-and-for-the-legal-counsel)).
- **An agreement with the relay's operator** (**Owner's decision**, section 9), and a list like [UT10 of own requests](own-requests.md#1210-ut10-the-host) that is gone through on the relay.

**In the documents, before any code**

- **A change to own requests** ([its rule UR4](own-requests.md#4-the-rules-about-the-list)): the relay beside the "one host" of UR3; rules UC1 and UC2, which make each request a constant `GET` with three header fields and no body, where a sealed request is the body of a `POST` to the relay[1] and differs each time; the request to the relay and the sealed request in its sections 3.2 and 5.1; the table of its section 8.1; rule UL4; facts N1, N3, N5, N6 and N14; the two notes in Settings that say "The server sees the internet address it comes from"; and its model. The notice is then looked at again (UN3).
- **Its tests.** The standard has a client "generate a new HPKE context for every request",[1] so two sealed requests do not look alike from outside. Test UT1, which compares each request byte for byte with the document, and test UT2, which watches two copies from outside and finds the same bytes, would have to compare at a stand-in receiver, after opening. This is this note's reading.

## 6. Who could run the relay

No company and no project was asked. The middle column is what is published, on the organisation's own pages unless it says otherwise.

| Who | What is published | What that means here |
| --- | --- | --- |
| Fastly | Mozilla and Google each name it as the company that runs their relay.[2][3] "To implement Fastly's OHTTP Relay, you must contact Fastly at sales@fastly.com to begin the onboarding process."[9] The customer "will not be able to use the control panel or API to control your OHTTP-enabled service configuration" and "will not be able to log any personally identifiable information."[9] It bills "based on a combination of bandwidth (per GB) and requests (per 10,000)".[9] It also has a relay for tunnels ([section 4.2](#42-a-tunnel)) | A customer who cannot turn on a log is the separation that [section 2](#2-what-a-relay-is-and-what-it-cannot-do) asks for. No price is published. A first step would be a letter to its sales office: **Owner's decision** ([section 9](#9-for-the-owner-and-for-the-legal-counsel)) |
| Cloudflare | "Cloudflare OHTTP Relay is currently in closed beta."[10] Its proxy for tunnels is for "Enterprise customers" ([section 4.2](#42-a-tunnel)) | Not open to this project today without asking. No price is published. Asking is the **Owner's decision** (section 9) |
| Oblivious Network | A company that sells relays for Oblivious HTTP by subscription, with a price list ([section 7](#7-what-it-costs)). "We do not store IP addresses in any of our logs."[13] "We record only the minute a request was made, without seconds or milliseconds."[13] "Billing information, including the number of requests, the duration of requests, and bytes used, is retained indefinitely. Incidental information, meaning gateway URLs, status codes, and region codes, is deleted after 90 days."[13] On size: "There are no hard limits, although very large requests or responses may slow things down. Chunked OHTTP works end to end."[13] It publishes its agreement on data, which "is governed by the laws of California, in the United States",[14] and which names six companies as hosts of its relays, five given as in the USA and one as in Luxembourg.[14] | The one whose cost can be worked out today, and the one that can be had without a sales office. By its pages it keeps one line for each request, with the minute, and such "logs may be retained for up to 90 days":[14] more than rule UL1 lets the makers' own host keep, which is totals for each day ([question 4 of section 9](#9-for-the-owner-and-for-the-legal-counsel)). The customer sets a relay up and changes it ("You can list, create, update, and delete relays"),[13] and its page says that limits on requests can be set "for each client IP address",[13] so addresses are handled for more than passing on where that is turned on. Nothing was found, or looked for, on who else uses it |
| An organisation that is independent of the makers and runs a relay or a forwarding proxy on a server of its own: another project, a foundation, a university | There is a precedent outside browsers. A project for Bitcoin payments lists relays that independent organisations run, and asks that each "is run independently of every other listed operator, with no shared owners, staff or control".[15] It tells those who run one: "Default your wallet to other operators' directories and let others default to yours."[15] | The cheapest in money, and the way to option C with the least to build, and to option E. None is known to the team. Finding one means approaching people: **Owner's decision** (section 9) |
| The makers, or anybody on an account on which the makers could turn on a log of addresses | | Not a relay ([section 2](#2-what-a-relay-is-and-what-it-cannot-do)) |
| The Tor network's own relays | | Option D only |

One more thing is published about the first two, by a competitor of theirs and not by them. Oblivious Network writes that Fastly offers its relay "only to customers already signed to an enterprise support contract of $2,000 per month or more", and Cloudflare its own "only to existing enterprise customers, who must go through an additional application process."[25] Neither company's page says so, and this note could not check it.

## 7. What it costs

**Money, for a relay of option B.** One price list was found. Its smallest plan is 15 US dollars a month for "2.62 million requests per month" and "Includes 2.63 GiB bandwidth"; the next is 50 dollars for "13.14 million requests per month" and "Includes 13.14 GiB bandwidth". Further traffic is billed by region, from "North America, Europe at $0.03 per GiB" to "Africa, India at $0.15 per GiB".[12] The table is arithmetic from that list, and not an offer. Its last two columns are the same copies with all of them in the cheapest region and with all of them in the dearest.

| Copies in use | Requests a month | Through the relay a month | Plan | Together, at $0.03 per GiB | Together, at $0.15 per GiB |
| --- | --- | --- | --- | --- | --- |
| 1,000 | 61,000 | 112 GiB | $15 | about $18 | about $31 |
| 10,000 | 610,000 | 1,122 GiB | $15 | about $49 | about $183 |
| 100,000 | 6,100,000 | 11,222 GiB | $50 | about $386 | about $1,731 |

The arithmetic rests on assumptions. Four of them push the numbers up:

- every copy has both checks on and runs every day;
- the lists change every day;
- an index is as large as it may be, 64 kB (UC6);
- there is one new version a month. Nobody has decided a rhythm of releases, and this is a guess.

Four may hold them down:

- the lists file is taken at today's 1.9 MB ([note 3 of section 12 of the blocker's lists](blocker-lists.md#12-for-the-owner-and-for-the-legal-counsel)), and a package at the size of the one build that has been published, 61,577,643 bytes (`shell-0.2.0-windows-x64.zip` of release v0.2.0). Both may grow;
- traffic is counted once. The page does not say whether it is counted on both sides of the relay;
- sealing is taken to add nothing to a message;
- a failed check that is tried again is not counted.

From 10,000 copies on, most of the sum is traffic, and nearly all the traffic is lists and packages. The makers' host sends the same bytes once more, to the relay; that is not in the table, since there is no host whose prices could be read.

| What | Its price, as published |
| --- | --- |
| A relay from Fastly | Not published[9] |
| A relay from Cloudflare | Not published; a closed beta[10] |
| A proxy for tunnels from either | Not published[22][23] |
| A receiver that Cloudflare runs, in place of the makers' own | "You will pay $5/million requests, with a free tier of 1 million requests/month"; it "is now available as an add-on to Pro, Business, and Enterprise CDN plans"[11] |
| A small rented server, for an organisation that runs a relay, a forwarding proxy or a mirror itself | One hosting company's list has cloud servers from "€ 5.49 per month, excl. VAT",[20] and its page on traffic gives "20 TB for EU" as included with a cloud server.[21] The table's 100,000 copies come to about 12 TB a month |
| Tor | Nothing is paid to a relay |

**What is not money,** and in this note's judgement weighs more:

- the work of [section 5](#5-what-oblivious-http-would-take), in networking and updates, which the roadmap counts as security-critical;
- updates that depend on two parties being up, the host and the relay ([section 3.1](#31-what-a-relay-could-do-to-a-copy));
- one more party that sees the address of every copy that checks, of which the writers of the notice are told (UL4), and an agreement to keep;
- for a partner's own server, somebody's care for as long as the browser is in use.

## 8. Recommendation

This is the team's recommendation. What in it needs the owner is marked in [section 9](#9-for-the-owner-and-for-the-legal-counsel).

1. **Nothing is built now, and the first build that makes own requests does not wait for a relay.** There is no host yet, and no door. Until the written answer that own requests waits for exists, both checks are off in a new profile, and a person who turns one on has read that the server sees the address the request comes from ([its rule UO2](own-requests.md#91-the-rules) and [its section 10.3](own-requests.md#103-the-words)). Rule UL1 stays the protection: the host uses an address to answer and writes it nowhere. Section 8.2 of own requests can stand as it is. Not waiting has a price: a relay that is added later changes to whom the browser sends, so the notice is looked at again for the people who already use the browser, and those who write it decide whether its first step is shown to them again (UN3).
2. **When a relay comes, it is Oblivious HTTP (option B), for all three requests, and no request goes round it.** If the index went through a relay and the lists file did not, the makers' host would still see the address of every copy that keeps its lists up to date, on most days, since the lists change most days. Little would be gained.
3. **The relay is run by an organisation that is independent of the makers,** under a written agreement. This note proposes five things to hold a candidate against, and they are judgements: the makers cannot make it record or pass on addresses by any setting that is theirs to change; it keeps no address, and what it does keep is written down and can be stated; the agreement has gone to a qualified lawyer before it is accepted, as the list of UT10 in own requests asks of an agreement with a hosting company; it carries an answer of 60 MB; and its price is known. By what is published, no candidate can be recommended by name today: one has a price list and no record that this note could check, one is named by two makers of browsers and publishes no price, and one is closed.
4. **In this order:** a host; the owner's decision whether to spend on a relay and whom to approach; for the candidates, the questions of section 9 and a qualified lawyer's reading of the agreement; the owner's choice; the change to own requests ([UR4](own-requests.md#4-the-rules-about-the-list)), with the notice looked at again; then code.

**Why option B and not the others.** A second party is the one thing that no relay can do without, and own requests says that the makers have none. Four things speak for option B, in this note's judgement:

- it is the product that the companies in this trade describe for an application's own requests to its makers, where they describe their proxies for tunnels as being for people's browsing at large ([section 4.2](#42-a-tunnel));
- one company sells such a relay to anybody at published prices, and no such offer was found for a tunnel;
- it leaves the makers with neither the address nor the shape of the connection, where a tunnel leaves them the second;
- beyond a subscription at a known price, most of what it costs is work, which the team can do. The other ways to a second party begin with a partner or with a sales office, which only the owner can approach.

Option C would be less to build, and option E less still, but each needs either a partner that nobody knows of or, for C, a product that is sold for another purpose. Option D needs no partner, and would by default let whoever watches a copy's network learn that it uses Tor. Option A is what stands until then.

**What would change this recommendation.**

- **A partner.** If an independent organisation offers to run a plain forwarding proxy for this browser, a tunnel (option C) is the better choice in this note's judgement: there is less to build, the host keeps no further key, a package of any size passes, and a crash report could go the same way later. The makers would still see the shape of the connection, as they do today.
- **The trial of [follow-up 4](#10-proposed-follow-ups).** If a package of 60 MB proves unworkable through a relay, option B covers the index and the lists only. That is not enough for the sentence "the makers never see addresses", and the choice is then between waiting and option C.
- **No money and no partner.** Then option A stays, with UL1. Tor is not the fallback.

## 9. For the owner, and for the legal counsel

**No decision is needed to merge this note,** and none is needed before there is a host. Three things are the owner's and nobody else's when that day comes:

1. **Owner's decision (money).** Whether a relay is paid for, and with it a qualified lawyer's reading of the agreement, and a receiver that a company runs if the makers do not run their own. For the relay, the one published price list gives about 50 to 180 dollars a month for 10,000 copies in use and about 390 to 1,730 for 100,000, depending on where the copies are; some of the assumptions behind those numbers may be too low ([section 7](#7-what-it-costs)). The other companies publish no price.
2. **Owner's decision (a contract with a third party).** Which organisation runs the relay, and the agreement with it; and the like for a receiver that a company runs. A relay's operator is a new party that sees the address of every copy that checks, and the writers of the privacy notice are told of it (UL4). The team proposes criteria (point 3 of section 8) and does not choose.
3. **Owner's decision (approaching anybody outside).** Whether a company's sales office is written to for a price, and whether a project, a foundation or a university is asked to run a relay, a forwarding proxy or a mirror. The team contacts no outside project or company, so asking is the owner's to do or to allow. It is the way to every operator but the one with a price list.

**Questions for the legal counsel.** They are questions. This note does not answer them and gives no reasons of law.

| # | Question | What waits for it |
| --- | --- | --- |
| 1 | Once the three requests go through a relay, may the browser, the notice or the website say that the makers do not see the address? What do they have to say about the relay's operator? | Facts N5 and N6 of own requests, and its two notes in Settings |
| 2 | What has to be agreed with a relay's operator before the first request goes through it? Is an agreement that an operator publishes for all its customers enough? | The owner's second decision |
| 3 | Does it matter where the operator and the companies whose machines it uses are? The pages read for this note name the United States and Luxembourg ([section 6](#6-who-could-run-the-relay)). | The same |
| 4 | Rule UL1 lets the makers' host keep totals for each day, and no record of a single request that was answered. One operator says that it keeps a line for each request, with the minute, for up to 90 days. Does the relay have to keep to the points of UL1, or is it enough that the notice says what the relay keeps? | The criteria of section 8 |

## 10. Proposed follow-ups

None has been filed.

1. **For the owner:** the three decisions of section 9, once there is a host.
2. **For own requests, when a relay's operator has been chosen:** the change of [section 5](#5-what-oblivious-http-would-take), with its model and its tests, before any code (UR4).
3. **For the updater, with that change:** where the receiver's key is carried and how it is replaced (VK6, VK7), and what a copy does that slept through a replacement; what rule VK5 says once the host holds that key; and how long the door waits for a package that comes through a relay.
4. **A trial that needs no second party:** the sample client and server of the Rust library[18] on two machines of the team, with answers of 64 kB, 2 MB and 61.6 MB. It would show the time and the memory that one sealed message of each size takes, and how far the library gets with the variant in pieces. It tries the protocol, and shows nothing about privacy. The library goes through the checks that the repository has for a new dependency first.
5. **For whoever builds the door** ([follow-up 6 of own requests](own-requests.md#16-proposed-follow-ups)): the name it connects to, and the code that puts a request on the wire, are each in one place, so that a relay is a change in two places. A judgement, and no rule.
6. **For crash reports and the broken-site flow:** if a button that sends is ever specified (CH1, NW8), the change says whether a report goes through the relay ([section 3.2](#32-crash-reports-and-reports-of-a-site)).
7. **For the legal counsel:** the four questions of section 9, when the owner takes up the first decision.

## 11. Assumptions and limits

- **Nothing was built, run or measured.** No relay, receiver or client was started, and no library was compiled. What Oblivious HTTP would take ([section 5](#5-what-oblivious-http-would-take)) is read from the standard and from the specifications.
- **Nobody was asked.** Everything about a company or a project is from a page that it publishes, or that the text names, fetched on 19 December 2026. A page says what its writer wants said. Whether an operator keeps to its page was not checked and cannot be from outside.
- **Prices change,** and only one company publishes any. The table of section 7 is arithmetic on the assumptions that are listed under it. Four of them push the numbers up and four may hold them down, so the table is neither the most nor the least that a relay could cost.
- **This is not legal advice and contains no legal text.** Of the one agreement on data that was read, four facts were taken: which law it names, the companies it lists and their countries, and how long it says logs may be kept. Nothing was taken of what it means.
- **The search was not complete.** "This note found no browser that sends its check for updates through such a relay" and "no such offer was found for a tunnel" each mean what they say: the pages listed under Sources were read, and no survey was made. Other operators of relays and of proxies may exist.
- **Dates of the sources.** The standards are of January 2024[1] and June 2022.[5] Mozilla's post is of 12 October 2023[2] and Google's of 14 March 2024;[3] what either browser does today was not looked at. Tor Browser's design document is dated 15 June 2018 and describes a check that Tor Browser may no longer make.[4] Fastly's page on its relay says that it was last updated on 31 May 2023.[9] Cloudflare's pages on its relay and on its proxy both say 11 December 2026,[10][22] and its announcement is dated 18 December 2026, though its address holds another date.[11] The draft is of 18 February 2026,[17] and the IETF's page for it was read as it stood on the day.[24] The page on Arti says that it was last updated on 18 November 2026 and speaks of January 2026.[7] The hosting company's page on traffic says that it was last changed on 21 May 2024.[21] The other pages bear no date that was relied on.[6][8][12][13][14][15][16][18][19][20][23][25] A statement about a company or a project is a statement about its page on that day.
- **Judgements, not findings:** that a server on an account on which the makers could turn on a log of addresses is no relay, and that a rented network of servers is no independent mirror; that a relay's operator can tell the three files apart by their size, and so knows nearly what the host knows today; that a relay would matter most for a crash report; that a tunnel keeps the address from the makers as well as Oblivious HTTP does, for requests like these, and is less to build with a plain proxy; that requests which are the same from every copy cannot be told apart by the receiver in either case; that Tor is the wrong default; that no request should go round a relay; the five criteria of section 8, the four reasons for option B and the order of steps; that the costs that are not money weigh more; one new version a month.
- **The made-up values** are the numbers of copies in section 7.

## Sources

Each was fetched on 19 December 2026. Under each source stand the sentences this note relies on, copied from the page and compared with the page's text by a program. That check shows the sentence was on the page. Whether it supports what is said here is the author's reading.

<!-- sources: generated from the ledger -->

- [1] https://www.rfc-editor.org/rfc/rfc9458.txt — IETF: RFC 9458, Oblivious HTTP (January 2024)
  - "To achieve the stated privacy goals, the Oblivious Relay Resource cannot be operated by the same entity as the Oblivious Gateway Resource."
  - "the Oblivious Relay Resource knows the origin and destination of an Encapsulated Request and Response, yet it does not know the decrypted contents."
  - "Oblivious HTTP uses a one-to-one mapping between Oblivious Relay and Gateway Resources"
  - "The Client encodes the HTTP request in a binary HTTP message and then encapsulates that message using HPKE"
  - "Clients MUST generate a new HPKE context for every request"
  - "the key configuration MUST be authenticated and have integrity protection."
  - "It is critical to prevent the use of unique Client configurations, which might be used to track individual Clients"
  - "An Oblivious Relay Resource terminates TLS connections from Clients, so they see message boundaries."
  - "However, the relay can only refuse to forward messages; it cannot inspect or modify the contents of Encapsulated Requests or Responses."
  - "A relay MUST NOT add information when forwarding requests that might be used to identify Clients, except for information that a Client is aware of"
  - "Oblivious HTTP is simpler and less costly than more robust systems, like Prio [PRIO] or Tor [DMS2004], which can provide stronger guarantees at higher operational costs."
  - "Each request requires at least two regular HTTP requests, which could increase latency."
  - "Telemetry submission: Applications that submit reports about their usage to their developers might use Oblivious HTTP for some types of moderately sensitive data."
  - "In such cases, alternative technologies such as HTTP CONNECT (Section 9.3.6 of [HTTP]) can be used."
  - "An Oblivious Gateway Resource needs to have a plan for replacing keys."
  - "The Oblivious Gateway Resource does not learn the Client's IP address or any other identifying information that might be revealed from the Client at the transport layer"
  - "In practice, it is infeasible to reduce the number of active configurations to one."
  - "The Client sends a POST request to the Oblivious Relay Resource with the Encapsulated Request as the content of that message."
- [2] https://blog.mozilla.org/en/firefox/partnership-ohttp-prio — Mozilla: Built for privacy: Partnering to deploy Oblivious HTTP and Prio in Firefox (12 October 2023)
  - "We therefore need to partner with another independent and trustworthy organization to deploy each technology in Firefox."
  - "we’ve now taken the next step to engage Fastly to operate an OHTTP relay and Divvi Up to operate a DAP aggregator."
- [3] https://security.googleblog.com/2024/03/blog-post.html — Google Online Security Blog: Real-time, privacy-preserving URL protection (14 March 2024)
  - "The privacy server is operated independently by Fastly, meaning that Google doesn’t have access to potential user identifiers (including IP address and User Agent) from the original request."
- [4] https://2019.www.torproject.org/projects/torbrowser/design — The Tor Project: The Design and Implementation of the Tor Browser (15 June 2018)
  - "The check uses Tor to download the file"
- [5] https://www.rfc-editor.org/rfc/rfc9110.txt — IETF: RFC 9110, HTTP Semantics (June 2022)
  - "The CONNECT method requests that the recipient establish a tunnel to the destination origin server identified by the request target and, if successful, thereafter restrict its behavior to blind forwarding of data, in both directions, until the tunnel is closed."
  - "Proxies that support CONNECT SHOULD restrict its use to a limited set of known ports or a configurable list of safe request targets."
- [6] https://support.torproject.org/tor-browser/security/using-tb-safely — The Tor Project, support: Am I totally anonymous if I use Tor Browser?
  - "However, by default, it does not prevent somebody watching your Internet traffic from learning that you're using Tor."
  - "If this matters to you, you can reduce this risk by configuring Tor to use a bridge rather than connecting directly to the Tor network."
- [7] https://arti.torproject.org/FAQs — The Tor Project: Arti, Frequently Asked Questions (last updated 18 November 2026)
  - "As of January 2026: Arti is ready for use as a proxy or by developers interested in embedding Tor support in their Rust projects."
- [8] https://docs.rs/arti-client/latest/arti_client — docs.rs: the documentation of the crate arti-client
  - "establishes a connection to the Tor network, pulling in necessary state about network consensus as required."
  - "please expect a certain amount of breakage between now and us declaring arti-client 1.x."
  - "License: MIT OR Apache-2.0"
- [9] https://docs.fastly.com/products/oblivious-http-relay — Fastly: Oblivious HTTP Relay, product description (last updated 31 May 2023)
  - "To implement Fastly's OHTTP Relay, you must contact Fastly at sales@fastly.com to begin the onboarding process."
  - "You will not be able to use the control panel or API to control your OHTTP-enabled service configuration."
  - "You will not be able to log any personally identifiable information."
  - "We bill you for OHTTP Relay based on a combination of bandwidth (per GB) and requests (per 10,000)"
- [10] https://developers.cloudflare.com/ohttp-relay/get-started — Cloudflare: OHTTP Relay, Get Started (last updated 11 December 2026)
  - "Cloudflare OHTTP Relay is currently in closed beta."
- [11] https://developers.cloudflare.com/changelog/post/2026-12-10-ohttp-gateway-launch — Cloudflare, changelog: Cloudflare's managed OHTTP Gateway is now available (18 December 2026)
  - "The client sends encrypted requests to a third-party relay; the relay forwards them to your zone's OHTTP Gateway."
  - "Cloudflare decrypts them without seeing or exposing client IP addresses, and your servers only see plain HTTP."
  - "You will pay $5/million requests, with a free tier of 1 million requests/month."
  - "Cloudflare OHTTP Gateway is now available as an add-on to Pro, Business, and Enterprise CDN plans."
- [12] https://oblivious.network/pricing — Oblivious Network: Pricing Plans
  - "2.62 million requests per month"
  - "Includes 2.63 GiB bandwidth"
  - "13.14 million requests per month"
  - "Includes 13.14 GiB bandwidth"
  - "North America, Europe at $0.03 per GiB"
  - "Africa, India at $0.15 per GiB"
- [13] https://oblivious.network/faq — Oblivious Network: Frequently Asked Questions
  - "We do not store IP addresses in any of our logs."
  - "We record only the minute a request was made, without seconds or milliseconds."
  - "Billing information, including the number of requests, the duration of requests, and bytes used, is retained indefinitely. Incidental information, meaning gateway URLs, status codes, and region codes, is deleted after 90 days."
  - "There are no hard limits, although very large requests or responses may slow things down. Chunked OHTTP works end to end."
  - "Rate limits are optional and set per relay, as a number of requests per period for each client IP address."
  - "For each request, we record:"
  - "You can list, create, update, and delete relays"
- [14] https://oblivious.network/data-processing — Oblivious Network: Data Processing Agreement
  - "This Agreement is governed by the laws of California, in the United States"
  - "\| Fly.io \| OHTTP Relay Host \| USA"
  - "\| Gcore \| OHTTP Relay Host \| Luxembourg"
  - "These logs may be retained for up to 90 days."
- [15] https://payjoin.org/mailroom — Payjoin: Run Payjoin Infrastructure (Payjoin Mailroom)
  - "In every session the relay and the directory must be run by different entities."
  - "It is run independently of every other listed operator, with no shared owners, staff or control, and its mailroom does not share infrastructure with another entry."
  - "Default your wallet to other operators' directories and let others default to yours."
- [16] https://docs.rs/crate/ohttp-relay/latest — docs.rs: the crate ohttp-relay, version 0.0.11
  - "Both bootstrap features enable the server to forward packets directly to and from the OHTTP Gateway's TCP socket to negotiate a TLS session between the client and gateway."
- [17] https://www.ietf.org/archive/id/draft-ietf-ohai-chunked-ohttp-08.txt — IETF, OHAI working group: Chunked Oblivious HTTP Messages, Internet-Draft 08 (18 February 2026)
  - "This allows incremental processing of Oblivious HTTP messages, which is particularly useful for handling large messages or systems that process messages slowly."
- [18] https://raw.githubusercontent.com/martinthomson/ohttp/main/README.md — Martin Thomson: ohttp, a Rust implementation of Oblivious HTTP, README
  - "The `ohttp` crate uses either hpke or NSS for cryptographic primitives."
  - "This is disabled by default until it stabilizes."
  - "The server acts as both an Oblivious Gateway Resource and a Target Resource. You will need to provide your own relay."
  - "presently just reading"
- [19] https://raw.githubusercontent.com/martinthomson/ohttp/main/Cargo.toml — Martin Thomson: ohttp, Cargo.toml of the workspace
  - "license = "MIT OR Apache-2.0""
- [20] https://www.hetzner.com/cloud — Hetzner: Cloud, prices
  - "€ 5.49 per month, excl. VAT"
- [21] https://docs.hetzner.com/robot/general/traffic — Hetzner Docs: Traffic (last change 21 May 2024)
  - "\| CX Cloud Server \| 20 TB for EU"
- [22] https://developers.cloudflare.com/privacy-proxy — Cloudflare: Privacy Proxy, overview (last updated 11 December 2026)
  - "A MASQUE-based forward proxy that protects user privacy while preserving geolocation accuracy."
  - "Privacy Proxy is a managed proxy service that runs on Cloudflare's global network."
  - "proxy TCP and UDP traffic via HTTP CONNECT and CONNECT-UDP methods over HTTP/2 and HTTP/3."
  - "Users authenticate to the proxy without revealing which destinations they visit, and destination servers see requests from Cloudflare IP addresses without learning who made them."
  - "Authenticate users with Privacy Pass tokens for production deployments, ensuring privacy-preserving access control."
  - "Privacy Proxy is available as a managed service for Enterprise customers."
  - "Cloudflare OHTTP Relay (formerly Privacy Gateway) implements the Oblivious HTTP (OHTTP) standard for request-level privacy, hiding client IP addresses from application backends."
- [23] https://www.fastly.com/solutions/privacy-enablement — Fastly: Privacy Enablement
  - "MASQUE Relay is an essential component that may be used to construct a double-blinded privacy enablement service for general purpose web browsing."
  - "Fastly's Oblivious HTTP (OHTTP) Relay is a key component of a double-blinded privacy enablement service for APIs and other recipients of specially crafted HTTP requests."
- [24] https://datatracker.ietf.org/doc/draft-ietf-ohai-chunked-ohttp — IETF Datatracker: Chunked Oblivious HTTP Messages, the state of the draft
  - "RFC Ed Queue"
  - "Awaiting Formatting, Awaiting Reference Checker"
- [25] https://docs.oblivious.network/docs/ohttp/providers — Oblivious Network, documentation: Service Providers
  - "Fastly offers a completely bespoke Oblivious HTTP Relay product, but only to customers already signed to an enterprise support contract of $2,000 per month or more."
  - "Cloudflare offers the Cloudflare Privacy Gateway product, but only to existing enterprise customers, who must go through an additional application process."

<!-- sources: end -->
