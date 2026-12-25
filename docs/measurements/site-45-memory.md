<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Site 45: a page that takes memory without end

Issue #661, cause E of [`site-looks.md`](site-looks.md). Site 45 is position 45 of
[`compatibility-target-sites.csv`](compatibility-target-sites.csv). Measured on 22 and 23
December 2026 with a release build of `dev` on Linux, software rendering, every run under a limit
on memory.

## The cause

Two things come together.

**The page starts again and again.** Its scripts call `element.animate()`, which is switched off
(`dom_web_animations_enabled`). The call throws `a.animate is not a function`. The page catches the
error, throws the whole application away and builds it again, about every 140 ms, each time with
two new `<video>` elements. It ends when the page's library gives up ("maximum update depth"),
after about 50 rounds.

**Each of those videos took a media player at once.** A player holds decoders, their threads and
decoded frames. The garbage collector does not see this memory, so the elements that the page had
thrown away kept their players. At 2.4 GB the process had 567 threads, among them those of 108
players.

Peak memory with videos of 2560x1726 (HEVC) that are kept and do not play:

| Videos | 0 | 1 | 4 | 8 | 16 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Peak | 159 MB | 510 MB | 1.5 GB | 2.9 GB | 3.6 GB or more (ended by the limit) |

## The smallest page

It needs a video file beside it. It does what the site does:

```html
<!doctype html>
<div id="root"></div>
<script>
  let rounds = 0;
  function render() {
    const root = document.getElementById("root");
    for (let i = 0; i < 2; i++) {
      const video = document.createElement("video");
      video.preload = "metadata";
      video.src = "a.mp4";
      root.appendChild(video);
    }
    try {
      root.animate([{ opacity: 0 }, { opacity: 1 }], 200);
    } catch (error) {
      root.textContent = "";
      if (++rounds < 50) setTimeout(render, 100);
    }
  }
  render();
</script>
```

## The missing ability

`Element.animate` belongs to **#663**. Switching it on is not enough for this site: with the setting
on, the same loop goes on with `s.pause is not a function`, because the engine's `Animation` has no
`pause`, `play`, `cancel` or `finished`. `IntersectionObserver`, switched on, changes nothing here.

So the front page does **not** open with this change. What is mended here is that it could take all
the memory.

## The site with the limit on players

The front page as it is, release build, 1280x800:

| Players at most | Memory limit of the run | What happens |
| ---: | ---: | --- |
| none | 4 GB | ended by the memory limit after about ten seconds |
| 16 | 12 GB | levels off at 6.3 GB; 92 requests for a player are refused |
| 8 | 4 GB | three runs of 60 seconds, no memory kill; 100 requests refused in each |

With 8, the run's control group peaked at 3.1 to 3.2 GiB, and the largest resident memory seen for
one process, in a separate run of 40 seconds, was 3.8 GB. That is close to the 4 GB of the run, and
the page still ends in its own error. This is why the limit for videos is 8 and not 16. These runs
counted the players for the whole process. For this page, one site and nobody clicking, that is the
same count as for each script thread.

With a script that stands in for the missing animation methods, and `dom_web_animations_enabled`
on, the page stays up (heading and two videos present, peak 1.8 GB). The large picture area below
the header stays empty.

These runs were made before `IntersectionObserver` was switched on for every page (#656).

## What elements cost

Peak memory of one process with N kept elements that have a source and do not play: release build of
`dev` without a limit, under 4 GB, 25 seconds. "Sound" is a WAV file of a tenth of a second, "small
video" is the web platform tests' `movie_300.mp4` (2.8 MB), "large video" is the site's file.

| Element and source | 1 | 8 | 16 | 32 | 64 |
| --- | ---: | ---: | ---: | ---: | ---: |
| `audio`, sound | 203 MB | 208 MB | 212 MB | 221 MB | 238 MB |
| `audio`, small video | 228 MB | 397 MB | 597 MB | 950 MB | 1.6 GB |
| `audio`, large video | 527 MB | 2.8 GB | over 4 GB | over 4 GB | over 4 GB |
| `video`, small video | 239 MB | 479 MB | 751 MB | 1.3 GB | 2.3 GB |

An audio element decodes the picture of a video file too.

## What is mended

- Each script thread, that is each site of a tab, holds at most **8 media players for video elements
  and 16 for audio elements**. A page cannot use up the places of another site. A page with frames of
  several sites gets the limit for each.
- When the places are taken, the garbage is collected once, which frees the players of elements that
  the page has dropped. When there is still no place, the element reports that its source cannot be
  used (an `error` event).
- A refused element loads again when it is told to play. When a person has just clicked and there is
  still no place, it gets a player beyond the limit: one for each click. The place stays with the
  element while its `<source>` children are tried.
- An element whose source cannot be played gives its player up, also a `<source>` child, and so does
  one whose playback ends in a network or decoding error. After such an error the last picture
  stays.

On the front pages of target sites 1 to 45 (30 seconds each, nothing clicked or scrolled, a build
that allowed 8 players in the whole process) only site 45 was refused a player, 100 times. So no
other of these pages reached 8.

### Players that are taken back (issue #797)

- When every place is taken, a player is taken back from an element that does not play: first one
  that is paused or ended, out of view and used longest ago, then one that is still loading out of
  view and was never told to play, then one that is paused in view. There is an error only when
  none can be had.
- The page is told nothing. Position, duration, ranges, volume, speed and the last picture stay.
  A new player is made when the element is told to play or to seek; it asks for the resource again
  and goes to the position before it sounds or shows anything.
- An element keeps its player when the new one could not do that: a `MediaStream`, an element that
  an `AudioContext` reads, a `blob:` address that was given up before the player was taken, an
  endless stream, and a source without byte ranges once it is past its start.
- An element with `preload="none"` takes no player and fetches nothing until it is told to play.
- An element that nobody has told to play and that is out of view takes a player only until it has
  its first picture. When every place is taken it waits, without an error. Scrolling it into view
  asks again.
- No full garbage collection is made for an element that nobody waits to see, or for one that is
  only asked again after it waited.

The test pages are `media-limit.html`, `media-feed.html`, `media-reclaim.html`,
`media-reclaim-errors.html`,
`media-reclaim-waits.html` and `media-click.html` in `preck/headless/tests/pages/`.

Measured with release builds on Linux, software rendering, 23 December 2026.

A test page with N videos in a row, scrolled from top to bottom and back, two runs each. Peak
memory of the process, and how many videos ended in an error:

| Build | 8 videos | 30 videos |
| --- | --- | --- |
| Before (players are not taken back) | 660 and 664 MB | 648 and 662 MB, 22 errors |
| With players taken back | 703 and 701 MB | 891 and 877 MB, no error |

Site 45 under 4 GB, with the count for each script thread: three runs of 60 seconds, no memory
kill, no request for a player refused, peak 3.52, 3.63 and 3.77 GiB. That is higher than the 3.1 to
3.2 GiB above, which counted the players for the whole process, and close to the limit of the run.

Two sites with many videos, scrolled down and up: on coverr.co 37 of 45 videos ended in an error
before and none with players taken back; on mixkit.co 32 of 40 before and none after. mixkit.co
sets `preload="none"`, so its videos now fetch nothing until they are played.

What this does not do:

- It bounds the number of players, not their size. Larger videos than this site's take more, and 16
  audio elements that are each given a large video take more than 4 GB.
- The last picture of every element that gave its player back is kept in memory.
- A short sound that was never played takes a moment longer to start the first time.
- An element that is out of view in the page around its frame counts as in view.
- A page that goes on asking while all places are taken causes a collection for each request.

## Proposal: a memory limit for a content process

No content process has a limit today. The player limit closes this one way of growing; a page has
others.

### What ordinary heavy pages need

Peak memory of the front pages of target sites 1 to 45: release build, the whole browser in one
process, 1280x800, at most 30 seconds, under a limit of 4 GB. So each figure is more than the page's
own content process would hold.

| | Peak |
| --- | ---: |
| Median of 41 pages | 414 MB |
| 9 in 10 are at or under | 697 MB |
| The three largest | 868 MB, 996 MB, 1.5 GB |
| Site 45, before the limit on players | 4 GB, ended by the limit |

Sites 16, 20 and 31 ended before a figure was taken, and site 45 is left out of the first three
rows. Site 37 ran into the time limit at 868 MB. Not measured: scrolling, signing in, playing
films, maps, large web applications, long sessions. The limit must leave room for those.

### The limit

**4 GiB of resident memory for one content process, and not more than half of the machine's
memory.** That is more than twice the largest front page measured.

It needs each page in a process of its own (the process split). In one process there is no page to
end without ending the browser.

- **Windows:** the job object of the content process can carry a memory limit that the system
  enforces.
- **Linux:** a cgroup limit where the system hands the browser a cgroup of its own. Elsewhere the
  first process has to watch the resident memory of each content process. It must look often: site
  45 grew by 3 GB in half a second. A limit on the address space (`RLIMIT_AS`) is no substitute,
  because it counts memory that is only reserved.

### What a person sees

The page is replaced by a page of the browser: "This page used too much memory and was closed",
with a button to load it again. Other tabs and the browser go on. The browser never loads such a
page again by itself.
