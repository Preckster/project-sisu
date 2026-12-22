<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Measuring what goes round a proxy

[`measure.py`](measure.py) produced the table of [section 1 of the design](../proxy.md#1-what-the-browser-did-when-this-was-written). It needs Linux, `strace` and a debug build of servoshell with GStreamer (`./mach build`). For M9 the system's GStreamer must have the HLS plugin (`gst-plugins-good` or `-bad`).

```sh
python3 docs/design/proxy/measure.py              # every case
python3 docs/design/proxy/measure.py env-http     # one case
```

`SERVOSHELL` names another binary, `OUT` the directory for the traces and the browser's output. Each case takes up to 20 seconds.

For each case it prints what the fake proxy and the "direct" server were asked, every address that any process connected to, the `.invalid` names that went to a resolver, and what the page reported. A request at `DIRECT`, or a name in that list, in a case with a proxy is a leak (in `no-proxy`, the requests to the excepted `127.0.0.1` are meant to be direct). `none` has no proxy and is a weak control: it shows that the detector sees a direct lookup, of `secure.invalid` and `media.invalid`. It does not show the other rows. `plain.invalid` and `ws-name.invalid` were not looked up in it: the page comes from `127.0.0.1`, a trustworthy origin, so the `http:` request is blocked as mixed content, and the `ws:` one failed without a lookup too. [The leak test of the design](../proxy.md#7-tests-how-we-know-that-nothing-leaves-directly) has to do better (XT2).

It watches `connect`, `sendto`, `sendmsg` and `sendmmsg`, not `io_uring`, which nothing in the browser used. Names are recognised in ordinary DNS packets only; a resolver reached through a local socket shows as no name, so read the addresses as well.
