#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Where servoshell connects, and which names it looks up, under proxy settings (issue #539)."""

import base64
import hashlib
import os
import re
import socket
import subprocess
import sys
import threading
import time
from collections.abc import Callable

OUT = os.path.abspath(os.environ.get("OUT", "proxy-measure-out"))
BINARY = os.path.abspath(os.environ.get("SERVOSHELL", "target/debug/servoshell"))
os.makedirs(OUT, exist_ok=True)
LOG = []


def log(who: str, what: str) -> None:
    LOG.append(f"{who}: {what}")


def serve(name: str, handler: Callable[[str, socket.socket], None], port: int = 0) -> int:
    s = socket.socket()
    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    s.bind(("127.0.0.1", port))
    s.listen(64)

    def loop() -> None:
        while True:
            c, _ = s.accept()
            threading.Thread(target=guard, args=(c,), daemon=True).start()

    def guard(c: socket.socket) -> None:
        try:
            c.settimeout(20)
            handler(name, c)
        except Exception as e:  # noqa: BLE001
            log(name, f"(ended: {type(e).__name__})")
        finally:
            c.close()

    threading.Thread(target=loop, daemon=True).start()
    return s.getsockname()[1]


def read_head(c: socket.socket, buf: bytes = b"") -> bytes:
    while b"\r\n\r\n" not in buf:
        d = c.recv(65536)
        if not d:
            return buf
        buf += d
    return buf


def respond(c: socket.socket, body: bytes, ctype: str) -> None:
    c.sendall(
        f"HTTP/1.1 200 OK\r\nContent-Type: {ctype}\r\nContent-Length: {len(body)}\r\n"
        "Access-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n".encode()
        + body
    )


def websocket_answer(c: socket.socket, head: bytes) -> None:
    key = re.search(rb"(?i)sec-websocket-key: *(\S+)", head).group(1)
    accept = base64.b64encode(hashlib.sha1(key + b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11").digest())
    c.sendall(
        b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
        b"Sec-WebSocket-Accept: " + accept + b"\r\n\r\n"
    )
    time.sleep(1)


def page(direct: int) -> bytes:
    return f"""<!doctype html><title>t</title><link rel=preconnect href="http://preconnect.invalid/">
<link rel=dns-prefetch href="//prefetch.invalid/"><script>
const q = (u) => fetch(u, {{mode: 'no-cors'}}).then(() => console.log('OK ' + u), e => console.log('FAIL ' + u));
q('http://plain.invalid:8123/a'); q('https://secure.invalid/b'); q('http://127.0.0.1:{direct}/loopback');
for (const u of ['ws://ws-name.invalid:8124/c', 'ws://127.0.0.1:{direct}/ws']) {{
  const w = new WebSocket(u); w.onopen = () => console.log('OK ' + u); w.onerror = () => console.log('FAIL ' + u);
}}
</script><video autoplay muted src="http://media.invalid:8125/a.m3u8"></video>""".encode()


def answer(name: str, c: socket.socket, head: bytes, direct: int) -> None:
    line = head.split(b"\r\n")[0].decode(errors="replace")
    log(name, line)
    if b"upgrade: websocket" in head.lower():
        websocket_answer(c, head)
    elif "a.m3u8" in line:
        # A playlist of playlists: the next one has an absolute address, away from the proxy.
        playlist = f"#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=100000\nhttp://127.0.0.1:{direct}/variant.m3u8\n"
        respond(c, playlist.encode(), "application/vnd.apple.mpegurl")
    elif "variant.m3u8" in line:
        agent = re.search(rb"(?i)user-agent: [^\r]*", head)
        log(name, "  its " + (agent.group(0).decode() if agent else "User-Agent is missing"))
        playlist = (
            f"#EXTM3U\n#EXT-X-TARGETDURATION:2\n#EXTINF:2.0,\nhttp://127.0.0.1:{direct}/segment.ts\n#EXT-X-ENDLIST\n"
        )
        respond(c, playlist.encode(), "application/vnd.apple.mpegurl")
    elif " /page" in line or "page.invalid" in line:
        respond(c, page(direct), "text/html")
    else:
        respond(c, b"x", "text/plain")


def direct_server(name: str, c: socket.socket) -> None:
    head = read_head(c)
    if head:
        answer(name, c, head, DIRECT)


def proxy_server(name: str, c: socket.socket) -> None:
    first = c.recv(65536)
    if not first:
        return
    if first[0] in (4, 5):
        log(name, f"got a SOCKS greeting {first[:8]!r}")
        return
    if first[0] == 0x16:
        log(name, "got a TLS ClientHello (TLS to the proxy)")
        return
    head = read_head(c, first)
    line = head.split(b"\r\n")[0]
    auth = re.search(rb"(?i)proxy-authorization: [^\r]*", head)
    log(name, line.decode() + (f"  [{auth.group(0).decode()}]" if auth else ""))
    if not line.startswith(b"CONNECT"):
        answer(name, c, head, DIRECT)
        return
    c.sendall(b"HTTP/1.1 200 Connection established\r\n\r\n")
    inner = c.recv(65536)
    if not inner:
        return
    if inner[0] == 0x16:
        log(name, "  then TLS inside the tunnel")
        return
    answer(name + " (inside tunnel)", c, read_head(c, inner), DIRECT)


DIRECT = serve("DIRECT", direct_server)
PROXY = serve("PROXY", proxy_server)
P = f"127.0.0.1:{PROXY}"


def run(case: str, env: dict[str, str], url: str, prefs: tuple[str, ...] = (), seconds: int = 20) -> None:
    LOG.clear()
    trace = f"{OUT}/{case}.strace"
    clean = {k: v for k, v in os.environ.items() if not k.lower().endswith("_proxy")}
    clean.update(env)
    cmd = [
        "timeout",
        str(seconds),
        "strace",
        "-f",
        "-qq",
        "-s",
        "160",
        "-e",
        "trace=connect,sendto,sendmsg,sendmmsg",
        "-o",
        trace,
        BINARY,
        "--headless",
        "--window-size",
        "400x300",
    ]
    for p in prefs:
        cmd += ["--pref", p]
    cmd.append(url)
    with open(f"{OUT}/{case}.out", "w") as out:
        subprocess.run(cmd, env=clean, stdout=out, stderr=subprocess.STDOUT)
    print(f"\n=== {case}: env={env} prefs={list(prefs)} url={url}")
    for line in dict.fromkeys(LOG):
        print("  " + line)
    connects, names = {}, set()
    with open(trace, errors="replace") as f:
        for line in f:
            m = re.search(
                r"connect\(\d+, \{sa_family=AF_INET6?, sin6?_port=htons\((\d+)\)"
                r'.*?(?:inet_addr\("|inet_pton\(AF_INET6, ")([^"]+)',
                line,
            )
            if m:
                key = f"{m.group(2)}:{m.group(1)}"
                connects[key] = connects.get(key, 0) + 1
            for n in ("plain", "secure", "ws-name", "media", "page", "preconnect", "prefetch"):
                if re.search(rf"\\[0-9a-z]+{n}\\[0-9a-z]+invalid", line):
                    names.add(n + ".invalid")
    labels = {str(PROXY): "(the proxy)", str(DIRECT): "(direct server)", "53": "(DNS)"}
    print(
        "  connect():", {f"{k} {labels.get(k.rsplit(':', 1)[1], '')}".strip(): v for k, v in sorted(connects.items())}
    )
    print("  names sent to the system resolver:", sorted(names))
    with open(f"{OUT}/{case}.out", errors="replace") as f:
        seen = [ln.strip()[:200] for ln in f if re.match(r"(OK|FAIL|RTC) ", ln.strip())]
    for ln in dict.fromkeys(seen):
        print("  page: " + ln)
    sys.stdout.flush()


BOTH = {"http_proxy": f"http://{P}", "https_proxy": f"http://{P}"}
PAGE = "http://page.invalid:8080/page"
DPAGE = f"http://127.0.0.1:{DIRECT}/page"
cases = sys.argv[1:]


def want(c: str) -> bool:
    return not cases or c in cases


if want("none"):
    run("none", {}, DPAGE)
if want("env-http"):
    run("env-http", BOTH, PAGE)
if want("env-upper"):
    run("env-upper", {"HTTP_PROXY": f"http://{P}", "HTTPS_PROXY": f"http://{P}"}, PAGE)
if want("env-all"):
    run("env-all", {"ALL_PROXY": f"http://{P}", "all_proxy": f"http://{P}"}, DPAGE)
if want("env-http-only"):
    run("env-http-only", {"http_proxy": f"http://{P}"}, PAGE)
if want("noport"):
    run("noport", BOTH, "http://page.invalid/page", seconds=12)
if want("pref"):
    run("pref", {}, PAGE, prefs=(f"network_http_proxy_uri=http://{P}", f"network_https_proxy_uri=http://{P}"))
if want("socks"):
    run("socks", {"http_proxy": f"socks5://{P}", "https_proxy": f"socks5h://{P}"}, PAGE, seconds=12)
if want("bad-scheme"):
    run("bad-scheme", {"http_proxy": f"socks://{P}", "https_proxy": f"socks://{P}"}, DPAGE)
if want("tls-proxy"):
    run(
        "tls-proxy",
        {"http_proxy": f"https://user:secret@{P}", "https_proxy": f"https://user:secret@{P}"},
        PAGE,
        seconds=12,
    )
if want("no-proxy"):
    run("no-proxy", {**BOTH, "no_proxy": "127.0.0.1"}, PAGE)
if want("down"):
    dead = socket.socket()
    dead.bind(("127.0.0.1", 0))
    d = f"http://127.0.0.1:{dead.getsockname()[1]}"
    print(f"\n(nothing listens on {d})")
    run("down-remote", {"http_proxy": d, "https_proxy": d}, PAGE, seconds=12)
    run("down-local-page", {"http_proxy": d, "https_proxy": d}, DPAGE)
if want("webrtc"):
    stun = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    stun.bind(("127.0.0.1", 0))
    packets = []

    def stun_server() -> None:
        while True:
            packets.append(stun.recvfrom(2048)[1])

    threading.Thread(target=stun_server, daemon=True).start()
    html = f"""<!doctype html><script>
(async () => {{
  if (!window.RTCPeerConnection) return console.log('RTC no RTCPeerConnection');
  let step = 'new';
  try {{
    const pc = new RTCPeerConnection({{iceServers: [{{urls: 'stun:127.0.0.1:{stun.getsockname()[1]}'}}]}});
    pc.onicecandidate = e => console.log('RTC candidate ' + (e.candidate ? e.candidate.candidate : 'end'));
    step = 'channel';
    try {{ pc.createDataChannel('d'); }} catch (e) {{ console.log('RTC no data channel ' + e); }}
    step = 'offer';
    const o = await pc.createOffer({{offerToReceiveAudio: true}});
    console.log('RTC offer made');
    step = 'local';
    await pc.setLocalDescription({{type: o.type, sdp: o.sdp}});
    console.log('RTC local description set');
  }} catch (e) {{ console.log('RTC failed at ' + step + ': ' + e); }}
}})();
</script>"""
    path = f"{OUT}/webrtc.html"
    with open(path, "w") as f:
        f.write(html)
    run("webrtc-default", BOTH, "file://" + path, seconds=12)
    run("webrtc-on", BOTH, "file://" + path, prefs=("dom_webrtc_enabled=true",))
    print(f"  UDP datagrams at the STUN server: {len(packets)}")
