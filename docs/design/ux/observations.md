<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# UX direction: what was seen running

This file belongs to [../ux-direction.md](../ux-direction.md). It is the record behind every statement marked **(seen)** there.

## How the browsers were run

- **When:** 10 December 2026.
- **Where:** one Linux machine (x86-64), in a virtual display of 1366 by 860 pixels with a plain window manager. Nothing was run on Windows or macOS.
- **How:** each browser was downloaded from its maker that day and unpacked into a temporary folder without being installed, except Chromium, which was the package Debian provides. Each was started with a new, empty profile. Nothing was signed in to. First-run screens were clicked through, which in Firefox means its Terms of Use were agreed to for that throwaway profile. Data sharing: in Firefox the boxes were left as they came (one ticked, one not); in Brave both were unticked before finishing; in Vivaldi both switches were left off; in Edge "Reject all" was chosen. Offers to import and to make an account were skipped. Offers to become the default browser were skipped where a "Skip" was offered. For the ticked "default browser" boxes of Firefox and Vivaldi, no note was kept of whether the tick was cleared before going on; the system's default-browser setting was checked afterwards and had not changed. The keyboard and mouse were driven by a program, and a picture of the screen was taken after each step and read.
- **Pages opened:** each browser's own pages (new tab, settings, private window), one news site (`bbc.com/news`), and one page that asks for permissions on request (`permission.site`).
- **What is not here:** the pictures themselves. They show other makers' logos and artwork and are kept out of the repository.
- **A caveat for the Chromium family:** Brave, Chromium, Vivaldi and Edge were started with their sandbox switched off, which the test machine required. They show a warning bar for that, which an ordinary user never sees. It is left out below.
- **To repeat it:** download the same version, start it with an empty profile folder, and follow the steps in the order given.

## Firefox 162.0

From `download.mozilla.org`, British English.

1. **First start.** A box over the window: "Welcome to Firefox. By continuing, you agree to the Firefox Terms of Use and our Privacy Notice. To help improve the browser, Firefox sends diagnostic and interaction data to Mozilla." One button: Continue. Three rows below it: "Read our Terms of Use", "Read our Privacy Notice", and a closed row "Manage diagnostic and interaction data". Behind the box: buttons "Restore from Backup" and "Sign in".
2. **The closed row, opened:** "Send technical and interaction data to Mozilla" is ticked. "Automatically send crash reports" is not ticked.
3. **Next step:** "You're in safe paws", with a ticked box "Set Firefox as default browser", "Save and continue", and "Skip this step".
4. **Next:** "Pick a theme": Light, Dark, Device; twelve colours.
5. **Next:** "Give your browsing a boost", about extensions; "Sign in" at the top right.
6. **Last:** "Go anywhere. Synchronise everything.", with "Sign up or sign in" and "Start browsing".
7. No step offered to import. The machine had no other browser's profile for it to find. The bookmarks toolbar on the new tab page shows "Import bookmarks…".
8. **The window:** tabs on top. Toolbar, left to right: sidebar button, back, forward, reload, shield, address field ("Search or enter address"), bookmark star, a "VPN" button, an account button, extensions, menu.
9. **New tab (Ctrl+T):** the Firefox logo; a search box "Search with Google or enter address"; a row of shortcuts: Temu, AliExpress and adidas, each labelled "Sponsored", then Wikipedia, YouTube, Reddit, Add-ons for Firefox; a card "Get your local weather forecast" with "Use location"; a "Widgets" section with a world clock, a timer and a checklist. The bookmarks toolbar is shown on this page and was not shown on the news site.
10. **Menu:** at the top a banner "Synchronise your data everywhere", "Sign in". Then New Tab, New Window, New Private Window; History, Bookmarks, Tab groups, Downloads, Passwords, Extensions and Themes; Print, Save Page As, Translate Page, Find in Page, Zoom; Settings, More Tools, Help and Report; Quit.
11. **Settings (`about:preferences`):** a tab. "Find in Settings" at the top. Categories: Account and synchronisation, Home and startup, Search, Privacy and security, Passwords and autofill, Appearance, Downloads, Tabs and browsing; Accessibility, Languages, AI controls, Permissions and data. The page opens on "Account and synchronisation", whose first panel reads "Psst, Firefox isn't your default" with a "Make default" button, followed by "You're not signed in".
12. **The news site, shield clicked:** a panel with the site's name; "Connection secure"; a card "Firefox is on guard. You're protected. If we spot something, we'll let you know."; a switch "Enhanced Tracking Protection is on", with "If something looks broken on this site, try turning off protections."; "Clear cookies and site data"; "Privacy Settings". No number beside the shield. The address is shown without "https://", the site's name darker than the rest. The page showed its own box asking to agree to advertising cookies.
13. **Typing "rust" in the address field:** a first row "rust · Search with Google", then eight search suggestions, in the language of the country the machine's network is in, one of them with a company logo. A search-engine chooser sits at the left of the field.
14. **Private window (Ctrl+Shift+P):** the whole window is dark purple, with a mask in the tab and at the top right. The page: "You're off the record. We'll erase every search and sign-in when you close all your Private Windows. Firefox's built-in protections are on here too, like blocking trackers." and "Closing all your Private Windows deletes your cookies, history and site data.", with a link "Who might still be able to see my activity?".
15. **Location request** (the "Location" button on the permissions page): an icon appears at the left of the address field, and a panel hangs from it: "Allow permission.site to access your location?", "Learn more", buttons "Block" and "Allow". "Allow" is the coloured one. The page stays usable.
16. **Downloads (Ctrl+Shift+Y):** a separate window, "Library", with History, Downloads, Tags and All Bookmarks in a list at the left and a search field.

## Brave 1.101.63

From Brave's releases on GitHub (Chromium 159).

1. **First start** opens a page in a tab: "Privacy. By Default. Get Brave protection on every link you click. Just set Brave as default and browse. Privately." Buttons: "Set Brave as default browser" and "Skip".
2. **Next:** "Choose your theme": Match system setting, Light mode, Dark mode.
3. **Next:** "Want better search results? Join the movement, contribute to Brave Search. Help us fix the web by participating in Brave's Web Discovery Project…". Buttons: "Sure, I'll help" and "Maybe later".
4. **Last:** "Help make Brave better." Two boxes, both ticked: "Send diagnostic reports if you experience a crash or freeze." and "Share private and anonymous product insights about what features are being used by Brave's users." Button "Finish". Below: "Change these choices at any time in Brave at brave://settings/privacy."
5. No step offered to import. The bookmarks bar on the new tab page reads "For quick access, place your bookmarks here on the bookmarks bar. Import bookmarks now…". The bar is shown on the new tab page and was not shown on the news site.
6. **The window:** Brave draws its own frame; tabs are in the title bar. Toolbar: back, forward, reload, bookmark, address field; inside the right end of the field, the Shields button (a lion) and the Rewards button (a triangle); then Wallet, the assistant, menu. A narrow strip down the right edge: assistant, calls, wallet, bookmarks, reading list, add, settings.
7. **New tab (Ctrl+T):** a photograph with the photographer's name; a search box "Ask anything, find anything…"; three cards along the bottom: "Stats" (Trackers & ads blocked, Bandwidth saved, Time saved), "News" ("Turn on Brave News, and never miss a story"), "Rewards" ("Get paid for private ads you see in Brave", "Start using Brave Rewards").
8. **Typing "rust" in the address field:** rows "rust - Brave Search", two search suggestions, one suggestion with a logo and a description, and a last row "rust - Ask Leo". Nothing had been switched on to get these.
9. **The news site:** the box asking to agree to advertising cookies, which Firefox showed, did not appear. The lion has a small number on it. Its panel: the site's name, "Shields up for this site" with a large switch; "11 trackers, ads, and more blocked"; "Advanced options", closed; "If this site seems broken, try Shields down. This may reduce Brave's privacy protections."
10. **Settings (`brave://settings`):** a tab. "Search settings" at the top. Categories: Get started, Appearance, Content, Shields, Privacy and security, Web3, Leo, Sync, Search engine, Extensions; Autofill and passwords, Languages, Downloads, Accessibility, System, Reset settings. "On startup" is set to "Continue where you left off".
11. **Private window (Ctrl+Shift+N):** dark purple, with a sunglasses badge. The page: "Private window"; a search box; three cards: "Leave no trace on your device", "Browsing visibility" ("even in private windows—your browsing activity may still be visible to your ISP, network observers, or your employer"), and "Safety and anonymity. For more privacy, open a private window with Tor." The Rewards, Wallet and assistant buttons are absent from this window.
12. **Location request:** a label appears at the left of the address field, "Use your location?", and a panel hangs from it: "permission.site is asking you to: Know your location"; "Remember my decision", with a list set to "until I close this site"; buttons "Block" and "Allow", drawn alike; "You can change your site permission at any time."

## Chromium 156.0.8078.129

The package of Debian 13, already on the machine. This is not Google Chrome.

1. **First start:** no first-run flow. The window opens on a search engine's page, with three bookmarks of Debian's in the bookmarks bar.
2. **The window:** Chromium draws its own frame; tabs are in the title bar, with a tab-search button at the far left. Toolbar: back, forward, reload, home, address field, profile, menu.
3. **Settings (`chrome://settings`):** a tab. "Search settings" at the top. Categories: You and Google, Autofill and passwords, Privacy and security, Performance, AI innovations, Appearance, Search engine, Default browser, On startup; Languages, Downloads, Accessibility, System, Reset settings.
4. **Incognito window (Ctrl+Shift+N):** dark, with an "Incognito" label by the address field. The page: "You've gone Incognito. Others who use this device won't see your activity, so you can browse more privately. This won't change how data is collected by websites you visit and the services they use, including Google. Downloads, bookmarks and reading list items will be saved." Two lists: "Chromium won't save: Your browsing history; Cookies and site data; Information entered in forms" and "Your activity might still be visible to: Websites you visit; Your employer or school; Your internet service provider". A box: "Third-party cookies are blocked".
5. **Right-click on the empty part of the tab strip:** among other things, "Show tabs vertically". Choosing it took effect at once: the tabs moved to a panel on the left, with buttons to fold it, for tab groups and for tab search, and the toolbar moved up beside the window's buttons.
6. **Menu:** New tab, New window, New Incognito window; the profile; Passwords and autofill, History, Downloads, Bookmarks and lists, Tab groups, Extensions, Delete browsing data; Zoom; Print, Translate, Find and edit, Cast, save, and share, More tools; About Chromium, Settings, Exit.

## Vivaldi 8.3.4191.55

From `downloads.vivaldi.com`.

1. **First start** is ten steps, shown as ten dots.
   1. "Let's get you set up!" Two switches, both off: "Set up Vivaldi for keyboard use and assistive technology" and "Share crash reports to help us improve product quality", with the note "Crash reports include the most recently visited webpage. It may send more personal information which is promptly deleted."
   2. "Sign up for a free Vivaldi account. Enter your email to get started". The only button is "Skip".
   3. "Get the most from Vivaldi": boxes "Set Vivaldi as Default Browser" and "Import from Other Browsers", both ticked.
   4. "Bring your data to Vivaldi. Import bookmarks, history, passwords, tabs and your other data." The button is "Skip".
   5. "Pick your level of protection. The Ad and Tracker Blocker can be adjusted any time in settings." Four cards: Off; Light, which is selected ("Blocks most trackers and some ads."); Strong ("Blocks more trackers and ads. Sites might break."); Aggressive ("Blocks almost all trackers and ads. Sites will break.").
   6. "Choose a style": Simple, Classic (selected), Vertical Left, Vertical Right, Auto-hide, Bottom, each with a small picture.
   7. "Choose a theme", with a switch "Follow Operating System Theme Color".
   8. "Pick your panels": Bookmarks, Downloads, History, Notes, Translate, Windows and Tabs, Sessions, Reading List.
   9. "Easy access to your favorites. Open any app or page as a Web Panel."
   10. "So much more than a browser! Your one stop shop with built in mail client, calendar and feed reader." A switch "Enable Mail, Calendar and Feeds", off. "Start Browsing".
2. **The window, in the "Classic" style:** Vivaldi draws its own frame. Top row: the Vivaldi menu, a "Workspaces" list, the tabs. Second row: panel button, back, forward, reload, address field, bookmark, a "VPN" button, a profile picture. A bar of panels down the left edge. A status bar along the bottom with a zoom slider and a clock.
3. **Start page (Ctrl+T):** "Home", "Shopping", "Travel" across the top; a search box "Search Startpage"; five tiles, two of them a travel-booking site and a shop; a "Weather" card already showing a forecast for a named town, without location having been asked for; a "Privacy Report – Last 30 days" card with Requests blocked, Trackers blocked, Ads blocked, Bandwidth saved, Time saved.
4. **Settings (Ctrl+F12):** a window of its own. A search field. Categories: General, Sync; Appearance, Themes, Start Page; Tabs, Panel, Address Bar, Bookmarks, Search; Quick Commands, Keyboard, Mouse; Privacy and Security, Performance, Downloads, Webpages, Network; Mail, Calendar, Feeds; Display All. In the corner: "Love Vivaldi? Donate!". "Startup with" is set to "Last Session". Under "Updates": "Get the latest security fixes by allowing automatic updates of Vivaldi."

## Zen Browser 1.25.1b

From Zen's releases on GitHub.

1. **First start** fills the window: "Welcome to a calmer internet", and an arrow.
   1. "Bring your stuff along. Pick a browser to import your bookmarks, history and passwords from and pick up right where you left off." (Only "NO, start fresh." was offered: there was no other browser to find.)
   2. "Your space, your colors."
   3. "Pick your search engine. Choose your default search engine. You can always change it later!" Google is selected; Bing, DuckDuckGo, Ecosia and others follow.
   4. "Block ads and trackers? Zen can install uBlock Origin for you, so pages load cleaner and faster. You can remove it any time." "YES, block ads for me." is selected; the other is "NO, show me everything."
   5. "Choose the apps you use most." with "Skip for now".
   6. "Make Zen your default? Links from other apps will open in Zen. You can always change this later." "NO, still exploring my options." is selected.
   7. "All set? Let's get rolling!"
   Each step after the first has a "Back" link. No step asks for an account, and none asks about sharing data.
2. **The window:** no row of tabs and no toolbar. A panel on the left holds a menu button, a panel button, back, forward, reload, the address field (showing the site's name only), a folder of pinned tabs, "New Tab", and the open tabs. The page is a rounded card beside it.
3. **Ctrl+T:** no new page opens. A search box appears over the current page with a short list of sites.

## Mullvad Browser 16.0.4

From `mullvad.net`. Started from its program file directly, not through its launcher.

1. **First start:** no first-run flow. One bar: "Mullvad Browser has set your display language to English based on your system's language." The window opened at a fixed size, smaller than the screen.
2. **The window:** tabs on top. Toolbar: back, forward, reload, address field, then three buttons (judging by their icons: one to reset the session, Mullvad's extension, uBlock Origin), menu. No account, sidebar, VPN or assistant button.
3. **New tab:** the logo; "Developed in collaboration between the Tor Project and Mullvad VPN"; at the bottom, "Get more privacy by using the browser with Mullvad VPN." No tiles, no search box in the page, no feed.
4. **Typing "rust" in the address field:** one row, "rust — Search with DuckDuckGo". No suggestions.
5. **Settings:** Firefox's layout with fewer categories: Profiles, Home and startup, Search, Privacy and security, Appearance, Downloads, Tabs and browsing; Accessibility, Languages, Permissions and data, About Mullvad Browser. "Clear cookies and site data every time you close Mullvad Browser" is ticked and cannot be changed.

## Microsoft Edge 158.0.4370.61

From `packages.microsoft.com`.

1. **First start:** a blue screen with an empty white card, which never showed anything, with graphics acceleration on or off. Edge's first-run flow was therefore not seen.
2. **Second start. The window:** Edge draws its own frame; tabs are in the title bar, with a tab-actions button at the far left. Toolbar: back, reload, address field ("Search or enter web address"), favourites, one more button, a profile picture with a red dot, menu, and a "Chat" button. The favourites bar reads "Import favorites" and "For quick access, place your favorites here on the favorites bar."
3. **New tab page:** a search box; tiles: Microsoft 365, Booking.com, Temu, Aliexpress, eBay, Facebook, Linkedin, Microsoft Store; a "Sign in" button; an "msn" feed with sections and news cards. The page was in the language of the country the machine's network is in. On first display, a banner inside this page, headed (in translation) "Microsoft cares about your privacy", said that Microsoft and its partners use cookies to deliver, maintain and improve their services and advertising, gave "Number of partners (vendors): 1019", and offered "I accept", "Reject all" and "Manage settings". "Reject all" was chosen.
4. **Settings (`edge://settings`):** a tab. "Search settings", with "Most searched" shortcuts. Categories: Profiles, Passwords and autofill, Privacy, search, and services, Copilot and AI, Appearance, Default browser, Start, home, and new tab page; Languages, Downloads, Accessibility, System and performance, Reset settings; Extensions, About Microsoft Edge. The page opens on Profiles: "Sign in or create an account to sync your browsing data, history, passwords, and more." with buttons "Sign in with Microsoft", "Google", "Apple"; then Sync, Microsoft Rewards, Import browser data.
5. **InPrivate window (Ctrl+Shift+N):** dark, with an "InPrivate" label. The page: "InPrivate browsing"; a search box; "What InPrivate browsing does": "Deletes your browsing info when you close all InPrivate windows", "Saves collections, favorites, and downloads (but not download history)", "Prevents Microsoft Bing searches from being associated with you", "Masks your IP address from known trackers"; "What InPrivate browsing doesn't do": "Hide your browsing from your school, employer, or internet service provider", "Give you additional protection from tracking by default", "Add additional protection to what's available in normal browsing".

## Keys that were used

| Key | Where it was tried, and what it did |
| --- | --- |
| Ctrl+T | Firefox, Brave, Chromium, Vivaldi: a new tab. Zen: the floating search box. |
| Ctrl+L | Firefox, Brave, Chromium, Mullvad Browser, Edge: the address field. |
| Ctrl+Shift+P | Firefox: a private window. |
| Ctrl+Shift+N | Brave, Chromium, Edge: a private window. |
| Ctrl+Shift+Y | Firefox: the Library window, on Downloads. |
| Ctrl+F12 | Vivaldi: settings. |

## Not run

Safari, which runs only on Apple's systems. Arc, which does not run on Linux. Google Chrome itself. Anything on Windows.
