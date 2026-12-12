# OOS HTTP reference

The web remote of `oos-ui` answers on TCP port 8080 (`--web-port` on a computer; System > Network > Remote services
switches it, [network.md](network.md) 4). Every route is one arm of the `match` in `Http::answer`
(`ui/remote/src/http.rs`, the transport in the crate oos-remote: pages, uploads, key commands) or, asked last, in
`Site::answer` of `site::Ctx` (`ui/src/site.rs`, what the screen answers: its state, the last record, the pictures, an
update package, MCP); the MCP tools are in `site::mcp`. This page lists each of them with what it takes and what it
answers, read from the code. SCPI through MCP is the interpreter of [scpi.md](scpi.md).

Each entry carries one mark of [ADR 0055](adr/code/0055-the-remote-interface-is-stable-and-versioned.md) (the
marks below are its first ones, and the interface has no version query yet):

- **stable**: a client may build on it; a change that can break a client comes only after a deprecation;
- **experimental**: may change or go in any release;
- **internal**: listed so that this page and its check know every route; no part of the interface.

The text of an error message is not part of the interface; its status code is. `tools/http-coverage.py` (layer
`ratchet` of `tools/check.sh`) fails when a route of the two or an MCP tool has no entry here, when an entry
has no mark, when an entry names a route the code does not answer, or when a route has no arm in `methods_of` with
the methods of its entries.

## Requests

- HTTP/1.1, one request per connection: every answer says `Connection: close`. A body is read by its
  `Content-Length` (none: no body); chunked bodies are not read.
- Each route takes the methods in its heading below (`methods_of`): a `GET` route takes `HEAD` too, except `/cmd`,
  whose `GET` does something, and the live pictures `/screen.png` and `/screen.jpg`, whose status, type and length
  are known only once a picture is made; `/update` takes `GET` and `POST`. A `HEAD` gets the head of the `GET` with
  its `Content-Length` and no body, also when it is refused early (403, 413, 503). Another method gets 405 with an
  `Allow` header naming the ones the route takes. Before 0.1.15 only `POST`
  was told apart, every other method was taken as `GET` and a `HEAD` got the body too.
- The route is the path before `?`, as sent (no percent-decoding). Of the query parameters, `name` of
  `POST /waveform` and `c` of `/cmd` are percent-decoded (`+` is a space); `slot` is read as sent, so `slot=%31` is
  refused.
- Answers carry `Content-Type` (not one without a body: the 202 of an MCP notification, a 304), `Content-Length` (not
  a 304, whose length would be that of the picture it stands for) and `Cache-Control: no-store`. Before 0.1.15 a 413
  and a 503 had no `Cache-Control`, and the 202 an empty `Content-Type`. An answer above 48 KiB is sent from a thread of its own on the slow cores, at most two at once. A
  smaller one and the result of an upload go out as the client takes them, from an outbox that the frame
  loop writes from on every pass without waiting (ADR 0066). The connection closes when a client takes nothing for 2 s
  or has not taken the whole answer after 30 s; while eight answers wait, a ninth closes unanswered.
- Every answer holds its room in the reply budget of the remote transports (`oos_system::replies`,
  [ADR 0107](adr/code/0107-the-remote-transports-share-one-reply-budget-per-link-and-in-all.md)) from before it is
  made, when its size is known, until it is sent or its client is given up. Each connection is a link of its own. An
  answer that does not fit beside the others now is 503 `busy, try again`; one larger than a link may hold at all
  (64 MiB and 320 KiB) is 409 `reply too large for the web remote: use Storage on the scope`.
- A refusal before the request is read (403, 413, 431, 503) is written at once and not kept; the connection then
  waits up to 2 s for the client to close its side (16 such connections at most), reading away what it still sends,
  so the close does not reset the connection under the answer. Every refusal is logged (`oos-ui: web remote: 431 to
  <address>: ...`), also the 503 of the live pictures and of busy sender threads, and a route's own refusals (400,
  403 of another site, of `/cmd` or outside `net.allow`, 405, 409) with the method, the route and the reason (the first
  line of the answer); a 404 is not a refusal and is not logged. At most one line a second per
  status, with the number left out written on the next line of that status, or on a line of its own once the status
  has been quiet for a second (`net::RefusalLog`).

Limits (constants at the top of `ui/remote/src/http.rs`):

| What | Limit | Beyond it |
|---|---|---|
| request head | 16 KiB: no more is read before its end is in | 431 |
| body of `POST /update` | 70 MiB | 413 |
| body of `POST /waveform` | 128 MiB (`store::MAX_WAVEFORM_BYTES`) | 413 |
| any other body | 1 MiB | 413 |
| a body above 1 MiB | one at a time (a waveform being parsed counts) | 503 as soon as the head is in |
| requests being read | 8, of them 6 from one client (an IPv4 address, or an IPv6 /64; the IPv4 and IPv6 address of one computer count as two) | 503 at accept |
| new connections taken in one pass | 32, the refused ones among them (`net::MAX_ACCEPTS`, as SCPI, VXI-11 and HiSLIP) | wait in the kernel's backlog for the next pass |
| answers held for clients | the reply budget: 64 MiB and 320 KiB per connection (a live picture counts on the connection that asked for it, the answer to `POST /waveform` on the one that sent the file), about 145 MiB for every remote transport together | 503 when it does not fit now, 409 when it never fits |
| time | 10 s without data, 120 s for the whole request | connection closed, no answer |

### Memory and service bounds

What the server holds and does, per client and in all, from the code of `ui/remote/src/http.rs`, `ui/src/site.rs`
and `oos_system::net`. The server runs in the frame loop and never waits for a client (ADR 0066). Host-only
accounting from the source; nothing here was measured on a unit.

**Request heads.** Before the end of its head is in, no more than 16 KiB of a connection is read; a head that has
not ended there is answered 431. While the connection's request is not complete, every pass copies its head once (to
text, to find the length and the route).

The rows follow the path an answer takes, not its size: every `Body::Later` answer of the program, and the page of
`GET /update`, goes to a sender thread however small it is.

| Stage | Per client | In all | Work in the frame loop | Given back |
|---|---|---|---|---|
| Request being read (`pending`) | Before its head is in: up to 16 KiB. Once the head is in, room for head plus `Content-Length`: up to 1 MiB of body, or one large body up to 70 MiB (`/update`) or 128 MiB (`/waveform`) | 8 connections, 6 from one client; at most one large body among these and the parser (checked when a head comes in) | Up to 2 MiB read per connection and pass (16 MiB for 8), one head copy per pass | Answered, refused, idle 10 s, older than 120 s, closed by the client, or the web remote switched off |
| Waveform being parsed (`wave`) | The whole request, moved to the parser thread without a copy, and the traces the parser makes from it | One. It leaves `pending` when it starts, so 8 new connections can come in meanwhile, none of them with a large body | None while parsing (its own thread, low priority). Then the frame loop puts the traces into the reference slot (`take_upload`, which commits every trace and makes the summary) and answers | When the frame loop has answered. Not when the client goes away, and not when the web remote is switched off: the parse runs to its end and its answer goes to whatever socket is left |
| `POST /update` | The package (up to 70 MiB) as read, then a copy of it in the staged file `/tmp/oos-update.upload`, on tmpfs | One; a second is refused while an update job runs | All of it: the signature and image hash are checked over the whole package, and the staged file is written, before the frame loop goes on | The request when answered; the staged file when the frame loop sees the install job end (`update_poll`). When the job cannot be started, the file stays until the next install job ends |
| Answer in the outbox (`sending`) | Head and body of an answer the server makes itself and keeps at most 48 KiB, with its room in the reply budget | 8 answers waiting; a 9th connection closes unanswered; 503 when the budget has no room | Up to 1 MiB written per connection and pass (`FLUSH_MAX`) | Out, client idle 2 s, not out after 30 s, or the web remote switched off |
| Answer on a sender thread | The whole head and body: an answer above 48 KiB, every `Body::Later` of the program, the page of `GET /update`; its room in the reply budget, reserved before it goes there (a `Body::Later` for its `most`, set to its length once made) | 2 sender threads for the whole process, shared with the live pictures (`ui/src/shots.rs`); one more is 503; the reply budget, 503 or 409 | The body of a `Body::Now` answer is made in the frame loop before it goes there (below) | Written, or a write fails or blocks for 30 s, or the web remote is switched off, which shuts the connections of its senders (`net::SenderGroup`): the thread ends and its room comes back with it |

So in all, apart from the parsed traces and the staged update: 8 requests of up to 1 MiB + 16 KiB each, plus one
large body of up to 128 MiB + 16 KiB of head, either being read or being parsed; about 137 MiB for the requests. The answers are
in the reply budget (at most about 145 MiB, shared with SCPI, VXI-11 and HiSLIP as they take it on).

`tests::a_slow_upload_holds_its_own_room_and_lets_another_client_through` (`ui/remote/src/http/tests.rs`) follows
one slow upload on loopback, with the request deadlines set far out so the time the computer takes does not decide
it. The room is kept for head plus `Content-Length` from the moment the head is in, and the request grows as its
bytes come, never past it. An ordinary client is answered meanwhile. The room is given back when the client goes
away and when the web remote is switched off.

Gaps, each reproducible from the code:

- **A sender thread's time is not bounded.** The 30 s write timeout counts per write call. A client that takes a few
  bytes at least every 30 s keeps its sender thread and the whole body for as long as it reads. Two such clients make
  every large answer and every live picture 503.
- **Some large bodies are made before admission.** `/wave.csv` (up to 2 000 000 points), `/la.csv` and `/wave.bin`
  are made in the frame loop (`Body::Now`) before the server knows whether a sender thread is free or the reply
  budget has room. A 503 or 409 then throws away that work. `/wave.bin` is answered up to the per-link limit of the
  reply budget (64 MiB and 320 KiB with its head), 409 above it.
- **`POST /update` works in the frame loop.** Checking a 70 MiB package and writing it to tmpfs stops the screen and
  the keys for as long as that takes.
- **What outlives the client.** A waveform parse runs on after the client went away and after the web remote is
  switched off. (The sender threads end when the web remote is switched off.)
- **The parsed upload is outside the transport's account,** and **the requests have no byte count**: their bounds
  follow from the constants. The answers do (`Budget::used`), but nothing reports it yet.

Proposal for a following change, with a test for each limit:

1. **Bounded heads:** done (431, `tests::a_head_over_16_kib_is_431_and_no_more_of_it_is_read`).
2. **Pre-admission:** take a sender slot before a large answer is made, and make the record exports `Body::Later`
   from a snapshot of the record, so the frame loop only copies a handle. Test: a site that counts its calls answers
   no export while both senders are held, and the client gets 503.
3. **Bounded refusal for slow readers:** give each sender thread a deadline for the whole answer, as the outbox has
   (`SEND_LIMIT`), with the limits injectable as in `oos_system::net::Limits`. Test: a reader that takes one byte at
   a time loses its sender at the deadline, and the next large answer gets the sender.
4. **The update off the frame loop:** check and stage the package on a thread of its own, and answer when it is done,
   as the waveform parse does. Test: the frame loop's pass stays short while a large package is checked.
5. **Accounting:** for the answers done (the reply budget,
   `tests::the_budget_is_given_back_when_a_reply_is_aborted_or_the_remote_switched_off`); for the requests: keep the
   bytes held per stage (pending, parser, staged update, outboxes, senders) in the server,
   and cancel or forget the parse and the senders' work when the web remote is switched off. Test: with eight
   clients, one of them large, the total stays at or below the figure above and returns to zero after each client's
   completion, disconnect or shutdown.

## Common answers

Every route can answer these; the body is `text/plain`.

409 has one meaning on every route: the scope could not give what was asked, and the body says why. That is either
the route's own reason (a refused package, no record, a record too long for the browser) or the reply budget's (an
answer larger than a connection may hold). Asking again with the scope as it is gives 409 again; a 503 may not.

| Status | Body | When |
|---|---|---|
| 403 | `refused` | a request another site made through a browser (`foreign`, below), on every route |
| 403 | `refused` | `POST /update`, `/mcp`, `/mcp/waveform/<file>`, `/files`, `/files/<file>` and `GET /report.tar` from a peer outside `net.allow`, when the head is in (body not read) |
| 404 | `not found` | a path that is no route, whatever the method |
| 405 | `method not allowed` | a route asked with a method it does not take; `Allow` names the ones it takes |
| 409 | `reply too large for the web remote: use Storage on the scope` | an answer larger than one connection may hold in the reply budget (also when it comes out larger on a sender thread) |
| 413 | `request too large` | a body above its limit (announced or sent) |
| 431 | `request head too large` | no end of the head in its first 16 KiB |
| 503 | `busy, try again` | a 9th request being read or a 7th from one client, a 2nd body above 1 MiB or waveform upload, a 3rd answer above 48 KiB, a 9th picture asked, an answer the reply budget has no room for now |

**Foreign** (`foreign` in `ui/remote/src/http.rs`): a request is refused when its `Host` names the scope neither by an
address nor by `localhost`, a single label or a `.local` name (DNS rebinding); when it has an `Origin` whose host and
port differ from `Host`; or when `Sec-Fetch-Site` is `cross-site` or `same-site`, except for a `GET` of `/`,
`/style.css`, `/update` and `/lxi/identification`, which a link may open. A client that sends neither `Origin` nor
`Sec-Fetch-Site` (curl, a script) is never foreign.

**net.allow** ([network.md](network.md) 6, `ui/system/src/netacl.rs`): without a list this network only, as the
firewall (link-local and the networks the scope is on); loopback always is. Each request is checked, so a change of
Allowed counts from the next one. Only `POST /update`, `/mcp`, the saved files (`/files`) and `GET /report.tar` look
at it; the firewall of the scope applies to every port.

## Routes

The status of an answer is chosen in `Http::answer`, by the route that makes it (before 0.1.15 it was read back from the
body's text): 400 for a request that is wrong in itself, 403 `refused`, 404 `not found`, 409 where the route says
the body is why it failed (`Site::answer`), 202 for an MCP notification, else 200.

### `GET /`

- Mark: **internal**
- Request: nothing.
- Answer: 200 `text/html; charset=utf-8`, the page of the web remote with its script (`PAGE`). Its script uses
  `/style.css`, the pictures, the downloads, `/stamp`, `/ui-state`, `/cmd` and `POST /waveform`.
- net.allow: no.

### `GET /style.css`

- Mark: **internal**
- Request: nothing.
- Answer: 200 `text/css`, the style sheet of the page and of the update page (`STYLE`).
- net.allow: no.

### `GET /screen.png`

- Mark: **stable**
- Request: optional header `If-None-Match` with the `ETag` of the picture the client has.
- Answer: 200 `image/png` with an `ETag`, the screen (60 to 175 KB). A client without the newest picture gets it at
  once when it is at most 300 ms old, else after a fresh copy. A client that has the newest one waits until the
  screen changes, at most 2 s (long poll), then gets 304 with no body, written in one write that does not wait (a
  head of under 200 bytes, which the empty send buffer takes). 503 while 8 requests wait for a picture or
  two large answers are being sent.
- Limits: pictures are made off the frame loop, only of a changed screen, at most 20 a second (`Shots`,
  `ui/src/shots.rs`).
- net.allow: no.

### `GET /screen.jpg`

- Mark: **stable**
- Request: as `GET /screen.png`.
- Answer: as `GET /screen.png`, the picture as `image/jpeg` from the video encoder (`ui/src/vpu.rs`). Where there is
  none, or after it failed (tried again after 60 s), the answer is `image/png`: the `Content-Type` says which.
- net.allow: no.

### `GET /screen.bmp`

- Mark: **stable**
- Request: nothing.
- Answer: 200 `image/bmp`, the screen as a 24-bit BMP (1.8 MB), made at the request (`bmp` in
  `ui/src/scpi/display.rs`, the picture of `:DISPlay:DATA?`): the screen is copied in the frame loop and encoded
  and sent on one of the two sender threads of the large answers (before 0.1.15 it was encoded in the frame loop).
  No `ETag`. 503 while two large answers are being sent.
- net.allow: no.

### `GET /vnc`

- Mark: **experimental**
- Request: nothing.
- Answer: 200 `text/html; charset=utf-8`, the page that shows the screen through noVNC (`vnc::PAGE`). Its script
  loads `/novnc.js` and opens the WebSocket `/websockify`; the mouse is a finger on the screen.
- net.allow: no.

### `GET /novnc.js`

- Mark: **internal**
- Request: nothing.
- Answer: 200 `text/javascript` with `Content-Encoding: gzip` and `Cache-Control: max-age=3600`: noVNC 1.7.0 as one
  module, as it lies in the program (`ui/web/novnc/`). Sent from a thread of the senders; 503 while two large
  answers are being sent. 404 where the program has no live picture.
- net.allow: no.

### `GET /websockify`

- Mark: **experimental**
- Request: a WebSocket upgrade (`Upgrade: websocket`, `Sec-WebSocket-Key`), from the scope's own page: 403 for
  another site's (`foreign`). Without the upgrade: 404.
- Answer: 101, then the connection stays and carries RFB 3.8 (VNC) in binary frames, security type None: the
  screen as rectangles of what changed: TightPNG for a viewer that takes it (noVNC), else ZRLE (every desktop
  viewer), else Raw. At most 50 updates a second, as many as the screen is drawn, and only while the viewer asks:
  screens are made ahead of its next request, and a viewer that names ContinuousUpdates and Fence (noVNC,
  TigerVNC) gets updates with no request each. A still screen is looked at only every 200 ms. The left mouse button
  is a finger: `down`, `move` and `up` of `/cmd`.
  The wheel and the keys act as those of a mouse and a keyboard on the scope (`wheel`, `keysym`): the wheel pans,
  with Shift the V/div, with Ctrl the zoom, with Alt the trigger level; the keys stand for the front panel and
  type into the on-screen keyboard while it is open. The right button is the touch-hold context menu (`context`).
  503 while four viewers are connected. A desktop VNC viewer gets the same protocol without the WebSocket on a port
  of its own, 5900, while Remote services > VNC is on ([network.md](network.md) 4); it shares the four places, and a
  fifth is refused in the protocol (the greeting, then no security type and the reason "Too many viewers ..."), not
  just closed.
- Limits: four viewers, each on a thread of its own on the slow cores at nice 10 (`vnc.rs`). An update request stays
  open until the screen changes, however long that takes, and a viewer with ContinuousUpdates is sent every change
  until it turns them off; a desktop viewer is sent nothing to see whether it is there. A viewer that is gone is seen
  by the TCP connection (keep-alive probes after 30 s, every 10 s, 6 of them), by a ping every 20 s for the web
  page, and where a system has no such probes (the desktop builds) by 10 minutes without a byte from it. Remote
  services > Web off ends them.
- net.allow: no (the screen, keys and knobs, ADR 0025).

### `GET /monitor.png`

- Mark: **experimental**
- Request: nothing.
- Answer: 200 `image/png`, the picture the monitor on the HDMI port gets (Display > HDMI), at the monitor's size
  (Layout and Waveform: at most 1920 x 1080 as `:DISPlay:HDMI` lays it out; Mirror: the panel's picture). It is made
  at the request: the frame loop copies the monitor's next picture (the GPU reads it back when System > Graphics is
  GPU), a thread encodes it, and the answer comes at the monitor's next frame, no `ETag`. An empty body
  when the monitor went away within 5 s. 409 `text/plain`: `No monitor is connected`. 503 while two large answers are
  being sent.
- Limits: one picture is encoded at a time (`MonitorShot`, `ui/src/shots.rs`).
- net.allow: no.

### `GET /wave.csv`

- Mark: **stable**
- Request: nothing.
- Answer: 200 `text/csv; charset=utf-8`, the last record as Storage > CSV writes it (`store::wave_csv`): a header
  `Time (s),CH1 (V),...` with the channels that are on, then one row per sample, the time as `%.9e`. 409
  `text/plain`: `No waveform yet`, or a record above 2 000 000 points (`WEB_CSV_MAX`), which goes as `/wave.bin`.
- net.allow: no.

### `GET /wave.bin`

- Mark: **stable**
- Request: nothing.
- Answer: 200 `application/octet-stream`, the last record in the binary form of Storage (`store::wave_bin`, `OOSW`
  and its header as [First Steps](../wiki/First-Steps.md#saving) describes it). 409 `text/plain`: `No waveform yet`.
- net.allow: no.

### `GET /la.csv`

- Mark: **stable**
- Request: nothing.
- Answer: 200 `text/csv; charset=utf-8`, the logic lines of the last record (`store::la_csv`): a header `Time
  (s),D<n>,...` with the lines shown, a row at the start of the record and one for every change, `0` or `1` per line,
  and a last row at its end. 409 `text/plain`: `No logic analyser record` (none, or the logic analyser is off).
- net.allow: no.

### `POST /waveform`

- Mark: **stable**
- Request: query `slot`, 1 to 10, the reference R1 to R10; `name`, the file's name for the display (its last path
  part, without control characters, at most 128 characters; `waveform.csv` without one). Body: the file as it is, any
  `Content-Type`; the formats `store::parse_wave` recognises by their header (`ui/store/src/import.rs`).
- Answer: `text/plain; charset=utf-8`. 200 `Loaded <name> into R<n>. ...` with a hint for the next step. 400 without
  a slot from 1 to 10 (409 before 0.1.15); 409 for a file that is refused, or when the session changed during the
  parse; the slot chosen before stays either way. 503 while another upload is parsed. The file is parsed on a thread
  of its own and the answer comes when the frame loop has taken the traces (seconds for a large file). Nothing is
  written to storage.
- Limits: 128 MiB.
- net.allow: no.

### `GET /ui-state`

- Mark: **experimental**
- Request: nothing; a `POST` gets 404.
- Answer: 200 `application/json`, one object (`Ui::workflow_state`, `ui/src/ui/workflow.rs`): `mode` (`live`,
  `reference`, `sim`), `running`, `busy` (SIM generating), `measurementBusy` (booleans), `source` (`CH<n>` or
  `R<n>`), `captures` (a number), `status` (`TRIGGERED`, `WAIT`, `AUTO`, `STOP`), `gate` (`screen`, `full-record`).
- net.allow: no.

### `GET /stamp`

- Mark: **experimental**
- Request: nothing.
- Answer: 200 `text/plain`, the scope's local time as `YYYYMMDD-HHMMSS` for the names of downloads
  (`Ui::file_stamp`); an empty body while the clock was not set in this boot ([network.md](network.md) 3).
- net.allow: no.

### `GET /report.tar`

- Mark: **experimental**
- Request: nothing.
- Answer: 200 `application/x-tar`, the problem report ([report.md](report.md),
  [ADR 0120](adr/system/0120-a-problem-report-is-a-redacted-bundle-the-scope-never-sends.md)): an uncompressed tar
  with the folder `oos-report/` (`report.json`, `report.txt`, `screen.png`, `SHA256SUMS`), at most 2 MiB, every line
  through the one redaction. The report is gathered in the frame loop; the screen is copied there, and the picture is
  encoded and the tar packed on one of the two sender threads of the large answers. The picture is the frame already
  drawn (with System > Graphics = GPU the one read back last), not one drawn for the report as the menu's report is,
  and may be of a state a frame or more before the screen's now. No screenshot, with a note, when that picture or the
  screen now shows what identifies the unit (a page with addresses or names, a dialog), or when System > Network >
  Show address was on for that picture or is on now: its top bar may hold the address. A request within a second of
  the last report gathered for a remote request (this route or `:SYSTem:REPort?`) takes that report again; whether
  it gets a screenshot is decided for each request, so repeated requests cost the frame loop one gather a second at
  most. 503 while two large answers are being sent. Nothing is written on the scope.
- net.allow: yes (403 `refused` outside it): the report says what the scope runs and how it is set.

### `GET /cmd`

- Mark: **experimental** (`tap` and `drag` name points of a screen whose layout changes)
- Request: query `c`, once or more, each a front-panel command of `ui/src/cmd.rs` that `cmd::remote_ok` lets
  through: `key <name|0xNN>`, `knob <name> <+n|-n|push>`, `tap <x> <y>`, `down <x> <y>` and `up <x> <y>` (a finger held on the screen: the page sends them for a press of 0.45 s
  or more), `move <x> <y>` (the held finger goes there), `wheel <x> <y> <n> [csa]` (n steps of a mouse wheel at a
  point, with Ctrl, Shift or Alt held), `keysym <down|repeat|up> <hex>` (a key of a keyboard by its X11 keysym), `context <x> <y>` (the touch-hold context
  menu at a point), `drag <x0> <y0> <x1> <y1> [hold]`,
  `workflow live|sim|load|measure|settings`.
- Answer: 200 `text/plain` `ok`; 403 `refused` when one `c` is another command, and then none of them runs (before
  0.1.15 the ones let through ran anyway). The commands of an `ok` run in the frame loop after the answer; `ok` says
  they were taken, not what they did. Without `c`: `ok`.
- net.allow: no (keys and knobs, ADR 0025).

### `GET /lxi/identification`

- Mark: **stable**
- Request: nothing.
- Answer: 200 `text/xml`, the LXI identification (LXI Device Specification 2011, 10.2; `lxi_identification`):
  manufacturer `OOS`, the unit's model as `*IDN?` names it (before 0.1.15 always `DHO924S`), serial number `0`,
  firmware `oos-ui <version>` with the version of the oos-ui that runs (up to 0.2.3 always `oos-ui 0.0.0`), and an
  instrument address per service offered: `TCPIP::INSTR` (VXI-11), `TCPIP::<port>::SOCKET` (the SCPI socket),
  `TCPIP::hislip0[,<port>]::INSTR` (HiSLIP). LXI version 1.5.
- net.allow: no.

### `GET /files`

- Mark: **experimental** (oos-plus)
- Request: nothing.
- Answer: 200 `application/json`, `{"files":[{"name":"scr-001.png","size":91234,"modified":1763900000}]}`: the files
  the scope saved (screenshots, waveforms, setups) in its save folder (Storage > save destination: the USB stick when
  it is used, else the storage folder, `--store-dir` on a computer), by name, at most 1000. Only regular files directly
  in the folder: no folder, no link, no hidden file (a name with a leading dot), none whose name `GET /files/<file>`
  would refuse. `modified` is in seconds since 1970 (0 where the file system gives none). A folder that is not there
  lists none.
- net.allow: yes, as `/mcp`. It has no switch of its own: it is read only and is answered while the web remote is on
  (Remote services > Web).

### `GET /files/<file>`

- Mark: **experimental** (oos-plus)
- Request: nothing; `<file>` is a `name` of `GET /files`, `%XX` taken (`my%20file.csv`).
- Answer: 200, the file as it is on the disk, read on a sender thread (as `/screen.bmp`: 503 while two large answers
  are being sent). The `Content-Type` is by the extension: `png`, `bmp`, `jpg`, `csv`, `txt`/`setup`/`oss`/`log`
  (`text/plain`) and `json`; every other, `html` and `svg` too, is `application/octet-stream`. 409 `text/plain`: `Not a
  file name of the save folder` for a name that is one path part no longer (a `/` or `\`, also as `%2f` or `%5c`,
  `..`, a leading dot, a `:`, a control character, over 255 bytes, a bad `%XX`), `No such file in the save folder` for
  a name that is no regular file there (a folder, a link, none), `The file is too large to download` above 128 MiB.
  The path is checked as text before the disk is asked; the server never follows a link or leaves the folder.
- net.allow: yes, as `/mcp`.

### `GET /mcp/waveform/<file>`

- Mark: **experimental** (oos-plus, ADR 0074)
- Request: nothing; `<file>` is the name in the `url` of a `waveform` answer, the source and the number of the call
  (`ch1-7.csv`).
- Answer: 200 `text/csv; charset=utf-8`, the file of that call of the MCP tool `waveform` (below): a header
  `time_s,v` and one row per sample, or `time_s,min_v,max_v` and one row per bucket (its first sample's time, its
  lowest and highest sample) when the record read was longer than the tool's `points`; time as `%.9e`, volts as
  `%.6e`. It is a temporary file for one download: each call has its own, the last 4 are kept (`FILES_MAX`, a
  fifth call deletes the oldest), and 2 minutes after its call (`FILE_TTL`) it is deleted, at the web server's next
  pass. 409 `text/plain`: a name no call gave, after those 2 minutes, once pushed out, or while Remote services >
  MCP is Off.
- net.allow: yes, as `/mcp`.

### `POST /mcp`

- Mark: **stable**
- Request: one JSON-RPC 2.0 message (no batch), Model Context Protocol over streamable HTTP with plain JSON answers:
  no session, no event stream. Methods: `initialize` (answers the `protocolVersion` asked, `2025-06-18` without one,
  capability `tools`, `serverInfo` `oos-ui` and its version, and `instructions`: numbered rules for the client's
  model, under 1000 characters, that name only tools of `tools/list`), `ping`, `tools/list`, `tools/call` with the
  tools below.
  `POST` only: another method gets 405 (before 0.1.15 any method was taken alike, and a `GET` got the parse error).
- Answer: 200 `application/json`, the JSON-RPC answer; errors as JSON-RPC errors with status 200: -32700 parse error,
  -32601 method not found, -32602 unknown tool. A message without `id` (a notification) gets 202 with no body
  and no `Content-Type`.
- Limits: 1 MiB.
- net.allow: yes, as soon as the head is in, for every method.
- Mode (oos-plus, Remote services > MCP, `remote.mcp`, [network.md](network.md) 4), read at each request: **Full**
  (the default) as above. **Read only**: `tools/list` names only the tools whose `readOnlyHint` is true, and `scpi`
  with that hint; `tools/call` of `configure`, `acquire`, `setup_decoder` or `measure_slot`, and of `scpi` with a message that holds a
  command whose header does not end in `?` (or a line break), answers `isError: true` with a text that says MCP is
  read only, and runs nothing. **Off**: every message with an `id` gets the JSON-RPC error -32001.

The tools are in `ui/src/site/mcp.rs` (oos-plus,
[ADR 0074](adr/code/0074-mcp-tools-are-typed-wrappers-over-the-one-interpreter.md)). `tools/list` gives each one an
`inputSchema` (`additionalProperties: false`; the measurement items, protocols and trigger types as an `enum`) and
the `annotations` `readOnlyHint` (true for those that do not change the scope), `destructiveHint` and `openWorldHint`
(false). Each typed tool, from `scope_state` on, is a fixed sequence of commands for the interpreter, one message at a
time: its answer is one JSON object, as `structuredContent` and as the one `text` content item. A command that queued
an error puts `"<command>: <errors>"` into the object's list `errors`, and the answer says `isError: true`; the errors
stay queued for `:SYSTem:ERRor?` and the tool `errors`. Arguments that are wrong (an unknown key, a value of the wrong
type or out of range, a word with a character other than a letter, digit, `_`, `-`, `+` or `.`) refuse the call before
any command runs: `isError: true` and one `text` that says which. Values are in base units; a value the interpreter
answers as `9.9E37` (none) is `null`.

### MCP tool `scpi`

- Mark: **stable**
- Request: argument `command`, a string: one SCPI program message (commands separated by `;`) for the interpreter
  (`Scpi::exec_message_checked`, [scpi.md](scpi.md)); a missing one is an empty message. Or `commands` (in place of
  `command`, oos-plus): a list of up to 64 program messages.
- Answer: one `text` content item: the answer of the queries, `ok` for a message without a query, an empty text for a
  query that answers nothing, `(binary response)` for an answer that is not UTF-8. A message that waits on `*OPC?`
  answers `isError: true` with a text, queues error -221, and drops the commands after it (the ones before it ran).
  With `commands`: the JSON object `ran`, a list of `{command, reply}` of the messages that ran, in order; the first
  message that queues an error ends the call, with `stopped_at` (its index from 0) and `errors`.
- Read back (oos-plus): after a message that ran without an error, each of its commands that sets something (not a
  query, not a common command `*...`) and whose entry in the reference of `scpi_reference` has a query without
  parameters is asked as that query, in the header the client sent (`:CHAN1:SCAL 0.5` -> `:CHAN1:SCAL?`). The text
  answer gets a line `read back <query> -> <answer>` for each, after the message's own answer; with `commands` a
  message's item gets `read_back`, a list of `{query, value}`. A query that queues an error reads back as
  `error: <errors>`, and its error stays queued. What the scope took shows there when it differs from what was sent.
  A command after a `;` without a leading `:` (relative to the one before) is looked up as written, from the root,
  and so is usually not read back.

### MCP tool `scope_state`

- Mark: **experimental**
- Request: no arguments.
- Answer: `channels` (one per input of the model: `channel`, `display` true or false, `scale`, `offset`, `coupling`,
  `probe`, `bwlimit`), `timebase` (`scale`, `offset`), `acquire` (`sample_rate`, `memory_depth`, `type`) and `trigger`
  (`type`, `status`, `sweep`, `source`, `level`, `slope`, `coupling`), each the answer of its query (`:CHAN<n>:SCAL?`,
  `:TIM:SCAL?`, `:ACQ:SRAT?`, `:TRIG:STAT?`, ...).

### MCP tool `measure`

- Mark: **experimental**
- Request: `items`, 1 to 20 items of `:MEASure:ITEM?` ([scpi.md](scpi.md), Scalar identifiers; any case);
  `source` and `source2`, optional (a pair item takes both, a single one `source`; without, the Measure menu's).
- Answer: `source`, and `results`, a list of `{item, value}` in the order asked, each from `:MEAS:ITEM? <item>[,<A>[,<B>]]`
  (`item` in the spelling `:MEASure:STRip?` prints). Asks only: no row is added to the measurement strip (for a value
  that is to be on the screen, `measure_slot`).

### MCP tool `measure_slot`

- Mark: **experimental**
- Request: `slot` (1 to 99, required); `item` (an item of `measure`), with `source` and, for a pair item, `source2`
  (`CHANn`, `Rn` or `MATHn`; without, the Measure menu's); or `clear` true. Not `item` with `clear`.
- Answer: `slot`, `item` (what the slot holds as `:MEASure:SLOT<n>:ITEM?` answers it, `VPP,CHAN1`) and `value`
  (null while it is not computed yet), after `:MEASure:SLOT<n> <item>[,<A>[,<B>]]` when `item` is given: the
  measurement is then a row of the measurement table with the badge `M<n>`. Without `item` the slot is only read; an
  empty slot is `isError` with the reason (`-221`, MEAS<n> is empty). With `clear`: `slot` and `cleared` true, the row
  is off the table. It can change the scope, so read-only MCP does not offer it.

### MCP tool `waveform`

- Mark: **experimental**
- Request: `source` (`CHAN1` by default, a reference `Rn` or `MATHn`), `record` `screen` (`:WAV:MODE NORM`, the
  default) or `memory` (`RAW`), `points` 2 to 100000 (10000), the rows of the file, `inline` 0 to 1000 (0), the
  points in the answer, `start` from 1 (1).
- Answer: `source`, `record`, `total_samples` (the record's length), `start`, `samples_read` (at most 1 Mi samples
  from `start`), `next_start` (null at the end of the record), `dt` and `t0` (s, of the first sample read), `unit`
  `V`, `clipped` (samples at the end of the WORD range), `stats` (`min`, `max`, `vpp`, `mean`, `rms`), and `file`:
  `url` (`http://<address>:8080/mcp/waveform/<file>`, a name of its own per call; the path alone while the scope has
  no address), `columns`, `rows`, `bytes` and `expires_in_s` (120) of the CSV that `GET /mcp/waveform/<file>` then
  serves for that long, the samples read
  as `points` rows. The samples are
  not in the answer, where they would fill a model's context: a client downloads the file (`curl -o`). With `inline`
  above 0 the answer also has `samples` (every sample, when there are no more than `inline`) or `minmax` (`inline`
  pairs `[low, high]`, each over an equal share of the samples) with `bucket_dt`. Numbers have six significant
  digits. Read as `:WAV:FORM WORD` and
  `:WAV:DATA?` with the scale of `:WAV:PRE?`; the interpreter's waveform selection (`SOURce`, `MODE`, `FORMat`,
  `STARt`, `STOP`), which every SCPI client shares, is as it was after the call. A start past the record's end is an
  error.

### MCP tool `decode_results`

- Mark: **experimental**
- Request: `offset` from 0 (0), `max_rows` 1 to 2000 (200).
- Answer: the table `EVENTS` (the decode table, the Events pane): `pending` true while the decoders compute (nothing
  else then), else `pending` false, `table`, `view` (messages, fields or lines), `columns`, `total_rows`, `offset`,
  `rows` (an object per row, keyed by the column titles, `Index` first: for a MIL-STD-1553 word Type, RT, T/R, SA, Mode
  code / words, Data, Status, Status bits, C/S payload, Error) and `next_offset` (null after the last row), and a hint
  how to show the table on the screen (`:DISPlay:LOWer EVENTS`). Also `diagnosis`, the sentences of the selected
  decoder that say why it decoded nothing or mostly errors and what to change (an empty array when it is fine;
  absent while it computes), and `signal`: `bit_rate_hz` (the rate the edges suggest), `min_v`, `max_v` and
  `error_fraction` (null where unknown): the same as `:DECode:DIAGnosis?` and `:DECode:DIAGnosis:FIGures?`.

### MCP tool `table`

- Mark: **experimental**
- Request: `name` (EVENTS, FIELDS, SEARCH, SEGMENTS, PEAKS, MEASURE; without it the list), `offset` from 0 (0),
  `max_rows` 1 to 2000 (200).
- Answer: without `name`, `tables` (`{name, what}`) and a hint. With it as `decode_results`: `columns`, `total_rows`,
  `rows` with the `Index` first, `next_offset`. As a file on the scope: `:TABLe:SAVE <name>` through `scpi`.

### MCP tool `errors`

- Mark: **experimental**
- Request: no arguments.
- Answer: `errors_queued`, the entries of `:SYSTem:ERRor?` oldest first, read until `0,"No error"`; the queue is then
  empty.

### MCP tool `scpi_reference`

- Mark: **experimental**
- Request: one of `header` (a command as a client sends it, short or long form, number suffixes and `?` as sent:
  `:CHAN1:SCAL?`), `appendix` (part of an appendix's title), `search` (what the command should do, in the client's
  own words) or `subsystem` (part of a subsystem's title), each a text of 1 to 200 characters; `search` and
  `subsystem` may stand together. `max_results` 1 to 50 (20) and `offset` (0) page the commands of `search` and
  `subsystem` and the rows of `appendix`. Without any: the subsystems and the appendices.
- A search ranks, it does not filter: a word counts most in a command's header (either form of a node), less in
  its description and its subsystem's title, least in its parameters, remarks and what its query returns. A word
  fits the same word, the same word with another ending (`averaging`, `averages`) and a word that starts with it
  (`measure`, `measurement`); words of two or three letters fit only whole. A command need not hold every word:
  the answer is the commands whose score is at least three quarters of the best one's, the best first and then in
  the manual's order. Before that, what a client says for a word of the reference counts as that word: phrases
  (`volts per division` is `channel scale`, `record length` is `memory depth`) and single words (`vertical` also
  fits `channel`, `glitch` also `pulse`, `i2c` also `iic`), and words that say nothing (`the`, `set`, `scope`) are
  left out. The lists are `PHRASES`, `ALSO` and `STOP` of `ui/src/site/mcp/reference.rs`; a test there keeps a
  list of such searches finding their command among the first five.
- Answer: for `header`, `found` and `commands`, each whole: `header`, `set`, `query`, `desc`, `subsystem`, `params`
  (`name`, `type`, `description`, `range`), `returns`, `example`, `related` (the headers of the commands its row of
  the reference names under See also, where it names any), `remarks`, `oos_extension`; with none found a `hint`.
  `desc` is the row's own sentence where the reference has one (What it does), else a summary made from the menu
  label. For `search` and `subsystem`, `total` and up to `max_results` `commands` from `offset` with `header`,
  `set`, `query`, `desc` and `subsystem`; `next_offset` and a `hint` when the list goes on. A `search` adds `items`
  when rows of the appendices hold every word of it (the setup keys left out), at most 8 rows: per appendix its
  title `appendix`, `about` (what the manual says of its use, which names the command that takes the item) and
  `rows`, so `peak to peak` answers the item `VPP` of `:MEASure:ITEM?`; with no command and no item a `hint`. A
  `subsystem` alone that names one subsystem adds `about` (the manual's text before its commands) and `examples`
  (its worked examples). For `appendix`, when one title holds the text: `appendix`, `about`, `total` and `rows`,
  each an object of the table's columns (and `table` where the appendix has several), `next_offset` when it goes
  on; else a `hint` and `appendices`. Without arguments, `subsystems`, each `title` and its number of `commands`,
  and `appendices`, each `title` and its number of `rows`. The data is the command chapter and the appendices of
  the SCPI Programming Manual, `docs/manual/commands.json`, built into oos-ui; it is read the first time the tool
  is called.
- Any tool whose command was answered -113 (undefined header), `scpi` among them, adds to its answer a text that
  names `scpi_reference`, so that a client looks the command up instead of guessing another name.

### MCP tool `configure`

- Mark: **experimental**
- Request: optional parts: `acquire` (`memory_depth`, `type`, `averages`), `timebase` (`scale`, `offset`),
  `channels`, a list of objects with `channel` (1 to the model's inputs) and `display`, `probe`, `scale`, `offset`,
  `coupling`, `bwlimit`, `invert`, and `trigger` (`type`, `source`, `slope`, `coupling`, `sweep`, `holdoff`, `level`).
- Answer: `applied`, the commands that ran without an error, in the order sent (the parts in the order above; in a
  channel the probe before the scale; in the trigger the source before the level), and `state`, what `scope_state`
  answers after them. A command the interpreter refuses does not stop the others. A key that is not known refuses the
  whole call with the list of the keys there are (`acquisition` is taken for `acquire`); `scope_state` adds `auto_roll`
  to `acquire`: with it on and a time base from 200 ms/div the record is the roll stream's, not the depth set.
  `decode_results` and `table` rows of a table with an Error column carry `ok`, false for a row that has one.

### MCP tool `acquire`

- Mark: **experimental**
- Request: `action`: `run`, `stop`, `single`, `force`, `autoset` or `clear` (`:RUN`, `:STOP`, `:SINGle`, `:TFORce`,
  `:AUToscale`, `:CLEar`).
- Answer: `done` (the command), `trigger_status` (`:TRIG:STAT?`) and `autoset_running` (`:AUToscale?`) right after
  it. It does not wait: one call is answered in one pass of the frame loop.

### MCP tool `setup_decoder`

- Mark: **experimental**
- Request: optional `slot` (from 1), `protocol` (a name of the list, any case), `input` (`WAVEFORM` or `LA`),
  `source`, `source2`, `cs`, `source4`, `threshold`, `state`, `auto` (true: after the others, `:DECode:AUTO` sets the
  decoder up for its signal: threshold between the levels, Polarity Auto, time base and depth for 10 samples a bit and
  a whole frame, one acquisition).
- Answer: `applied`, the commands that ran (`:DEC:SEL`, then `:DEC:PROT`, then the others), and `decoder`, the slot
  read back (`slot`, `protocol`, `state`, `input`, `source`, `source2`, `threshold`), and `decode_table`, a hint that
  the decode table is the Events pane, opened by `:DISPlay:LOWer EVENTS` and read by `decode_results`. Also
  `diagnosis` and `signal` as in `decode_results`, and with `auto` the array `auto`: what it changed with the old values,
  what it kept and could not do (the acquisition it arms has not finished in this answer: read `decode_results`
  again when `scope_state` says the trigger is stopped).

### MCP tool `screenshot`

- Mark: **stable**
- Request: no arguments.
- Answer: one `image` content item with `mimeType` `image/png` and the base64-encoded PNG in `data`. On a scope,
  a request is eligible for the next panel frame submitted after the frame loop accepts it, including a frame drawn
  on the CPU. Earlier submissions and independent HDMI frames cannot satisfy the request. Requests taken by the
  same submission share its pixel snapshot. In desktop mode the screenshot uses the canvas at the call.
- The PNG is encoded and sent on a background HTTP sender. On a scope, two screenshot requests can hold panel
  capture slots, including requests encoding a completed snapshot. When both slots are occupied, the call returns
  HTTP 200 with JSON-RPC error `-32000` and message `panel capture busy`. If both shared HTTP senders are busy when
  a response needs one, the server returns HTTP 503 with `busy, try again`.
- A cancelled capture, such as a renderer change or a lost submission, returns HTTP 200 with JSON-RPC error
  `-32000` and message `panel capture unavailable`. The same error is returned if the sender waits five seconds
  without receiving pixels. A new call can request a fresh capture.
- Scope capture behaviour is not yet verified on hardware.

### `GET /update`

- Mark: **internal**
- Request: nothing.
- Answer: 200 `text/html; charset=utf-8`, the update page: the state that `oos-update status --quick` prints, the
  result of the last job (`Ui::update_status`, `Ui::update_last`, `ui/src/ui/update.rs`), and the upload form
  (`update_page`, `ui/remote/src/http.rs`). The page is made and sent on one of the two sender threads of the large
  answers, since the state comes from a program that takes a while; 503 while both are busy. A program that has
  not answered after 10 s is stopped, and the page says so in place of the state. Before 0.1.15 it was
  made in the frame loop, and the screen stood still while `oos-update` ran.
- net.allow: no.

### `POST /update`

- Mark: **stable**
- Request: body: a signed package (`.oosupd`, [update.md](update.md)) as it is, for example `curl --data-binary
  @oos-dev.oosupd http://<scope>:8080/update`.
- Answer: 200 `text/plain` that says what happens (`signature ok, installing build ...`, or the start by kexec), and
  on its second line the package's provenance (`provenance: release v... of dekajoule/oos`, or that it is not a
  release, [update.md](update.md#release-statement)), or 409 `REFUSED: <reason>` (status 200 before 0.1.15) when a job
  runs, the signature or the image hash does not hold, the release statement is false, the scope takes only releases
  and this is none, or the package cannot be written or `oos-update` started (`Ui::update_upload`). The signature is
  checked before anything is written.
- Limits: 70 MiB.
- net.allow: yes, as soon as the head is in.
