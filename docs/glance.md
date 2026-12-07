# Glance

A host page that shows one trace and three readings on a 576×288, 16-level display, and changes the scope only after a
confirm. It is not part of the scope image. It talks to the web remote that is already there: `GET /ui-state` and the
MCP tools `scope_state`, `measure`, `waveform`, `configure` and `acquire` (`POST /mcp`).

The phone that draws the page has to be allowed by Remote services, the same list as MCP (ADR 0025). With MCP set to
read only, the page still shows numbers, and a write is refused on the confirm screen. The scale stays.

## Run it

Start the scope program on the computer, with no hardware:

```sh
(cd ui && cargo run -- --serve)
```

In another terminal:

```sh
cd glasses
npm install
npm test
npm run dev
```

Open the URL the dev server prints. It forwards `/mcp` and `/ui-state` to port 8080, so the page and the scope share
an origin. `npm run host` listens on the LAN for a phone on the same network. The dev server still has to reach the
scope; the phone talks to the dev server.

Until the scope answers, the lens shows a stand-in 1 MHz square and the word NO LINK. Those figures are not a capture.

## The lens

The trace tile is the last finished capture, about two cycles, redrawn when the capture count changes. The three
readings sit on their own tiles and refresh about twice a second. The list behind them is Vpp, frequency, rise, period,
duty, RMS, max and min.

| Control | What it does |
|---|---|
| Ring scroll | Move the highlight, the list row, or the pending 1-2-5 value. |
| Ring tap | Pin a list row, open confirm on a knob or on run, or apply. |
| Ring double-tap | Back. On confirm, drop the change. |
| Ring long-press | Push to talk while held. Someone else's speech is ignored. |
| Right temple scroll | Next or previous page, trace or list. |
| Left temple tap | Back. |

On the preview page the arrows and the wheel are the ring, Enter or a click is a tap, Backspace or a right-click goes
back, ] is the right temple and [ is the left. Hold Talk, or Space, and type the phrase. Without a transcriber the
phrase box is what was heard. A function `glanceTranscribe` on the page, taking the microphone bytes and returning
text, is used when the owner has set one. None is shipped.

A phrase that asks for a number is shown and does not write. `stop`, `run`, `single`, a voltage or a time open the
confirm screen. Anything else is shown and sent nowhere.

## Agent

The agent box is off. Tick it and Send posts one MCP tool. A tool that only reads runs at once. `configure`, `acquire`,
`setup_decoder`, `measure_slot`, an unknown name, and `scpi` that is not only queries stop on the confirm screen and
run on a tap. After the scope has refused a write, further writes are not sent.

This page was checked on the host, against its own tests. It has not been tried on a display or a scope.
