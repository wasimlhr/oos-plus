// SPDX-License-Identifier: GPL-2.0-or-later

import assert from "node:assert/strict";
import { test } from "node:test";
import { decideAgent, toolWrites } from "../src/agent.ts";
import { applyPending } from "../src/apply.ts";
import { formatDuty, formatReading, formatSi } from "../src/format.ts";
import { gestureFromBridge } from "../src/gestures.ts";
import { parseToolBody, type ScopeClient, type ToolResult } from "../src/mcp.ts";
import { initialModel } from "../src/model.ts";
import { applyPhrase, proposeAgent, reduceGesture } from "../src/reduce.ts";
import { applyPoll, readMeasure, readTrace, type PollSample } from "../src/poll.ts";
import { step125 } from "../src/scale.ts";
import { matchPhrase } from "../src/phrases.ts";

test("engineering format matches the lens figures", () => {
  assert.equal(formatSi(0.2, "V"), "200 mV");
  assert.equal(formatSi(1.24, "V"), "1.24 V");
  assert.equal(formatSi(200e-9, "s"), "200 ns");
  assert.equal(formatSi(1e6, "Hz"), "1 MHz");
  assert.equal(formatSi(18.2e-9, "s"), "18.2 ns");
  assert.equal(formatDuty(50), "50%");
  assert.equal(formatDuty(0.5), "50%");
  assert.equal(formatReading("VPP", null), "—");
});

test("volts and time step in a 1-2-5 sequence", () => {
  assert.equal(step125(0.2, 1), 0.5);
  assert.equal(step125(0.2, -1), 0.1);
  assert.equal(step125(0.5, 1), 1);
  assert.equal(step125(200e-9, 1), 500e-9);
  assert.equal(step125(1e-6, -1), 500e-9);
});

test("phrases map to one action and ignore the rest", () => {
  assert.deepEqual(matchPhrase("stop"), { kind: "acquire", action: "stop" });
  assert.deepEqual(matchPhrase("Run"), { kind: "acquire", action: "run" });
  assert.deepEqual(matchPhrase("single"), { kind: "acquire", action: "single" });
  assert.deepEqual(matchPhrase("ten millivolts"), { kind: "scale", volts: 0.01 });
  assert.deepEqual(matchPhrase("one microsecond"), { kind: "time", seconds: 1e-6 });
  assert.deepEqual(matchPhrase("what's the frequency?"), { kind: "measure", item: "FREQUENCY", label: "Frequency" });
  assert.deepEqual(matchPhrase("rise time"), { kind: "measure", item: "RTIME", label: "Rise time" });
  const unknown = matchPhrase("make coffee");
  assert.equal(unknown.kind, "unknown");
});

test("bridge events keep the ring, the temples, and a long press", () => {
  assert.deepEqual(gestureFromBridge(0, 2), { type: "tap", source: "ring" });
  assert.deepEqual(gestureFromBridge(2, 1), { type: "scroll-down", source: "right" });
  assert.deepEqual(gestureFromBridge(0, 3), { type: "tap", source: "left" });
  assert.deepEqual(gestureFromBridge(9, 2), { type: "long-press", source: "ring" });
  assert.deepEqual(gestureFromBridge(10, undefined), { type: "long-press-release", source: "ring" });
  assert.equal(gestureFromBridge(8, 2), null);
  assert.equal(gestureFromBridge(4, 1), null);
});

test("the ring moves focus, and a knob tap waits for confirm", () => {
  let model = initialModel();
  model = reduceGesture(model, { type: "scroll-down", source: "ring" }).model;
  assert.equal(model.focus, 1);
  model.focus = 3;
  const step = reduceGesture(model, { type: "tap", source: "ring" });
  assert.equal(step.model.page, "confirm");
  assert.equal(step.effect.type, "none");
  assert.deepEqual(step.model.pending, { kind: "scale", channel: 1, from: 0.2, to: 0.5 });
  const nudged = reduceGesture(step.model, { type: "scroll-up", source: "ring" }).model;
  assert.equal(nudged.pending && nudged.pending.kind === "scale" ? nudged.pending.to : 0, 0.2);
  const cancelled = reduceGesture(nudged, { type: "double-tap", source: "ring" }).model;
  assert.equal(cancelled.page, "scope");
  assert.equal(cancelled.pending, null);
});

test("a temple changes page and does not turn a knob", () => {
  const model = initialModel();
  const next = reduceGesture(model, { type: "scroll-down", source: "right" }).model;
  assert.equal(next.page, "strip");
  assert.equal(next.focus, 0);
  const pinned = reduceGesture({ ...next, listIndex: 3 }, { type: "tap", source: "ring" }).model;
  assert.equal(pinned.page, "scope");
  assert.equal(pinned.rail[0], "PERIOD");
  const back = reduceGesture(next, { type: "tap", source: "left" }).model;
  assert.equal(back.page, "scope");
});

test("a query is shown and a write waits", () => {
  const shown = applyPhrase(initialModel(), "rise time").model;
  assert.equal(shown.page, "ask");
  assert.equal(shown.askLabel, "Rise time");
  assert.equal(shown.rail[0], "RTIME");
  const pending = applyPhrase(initialModel(), "stop").model;
  assert.equal(pending.page, "confirm");
  assert.deepEqual(pending.pending, { kind: "acquire", action: "stop" });
  const ignored = applyPhrase(initialModel(), "make coffee").model;
  assert.equal(ignored.note, "Nothing was sent.");
  assert.equal(ignored.pending, null);
});

test("the agent is off, and a write confirms", () => {
  assert.equal(decideAgent(false, false, "measure", {}), "off");
  assert.equal(decideAgent(true, false, "measure", {}), "call");
  assert.equal(decideAgent(true, false, "acquire", { action: "stop" }), "confirm");
  assert.equal(decideAgent(true, true, "configure", {}), "refused");
  assert.equal(toolWrites("scpi", { command: ":MEAS:ITEM? VPP" }), false);
  assert.equal(toolWrites("scpi", { command: ":CHAN1:SCAL 0.2" }), true);
  const off = proposeAgent(initialModel(), "acquire", { action: "run" });
  assert.equal(off.model.note, "The agent is off.");
  assert.equal(off.effect.type, "none");
  const on = proposeAgent({ ...initialModel(), agent: true }, "acquire", { action: "run" });
  assert.equal(on.model.page, "confirm");
  assert.equal(on.effect.type, "none");
  const read = proposeAgent({ ...initialModel(), agent: true }, "measure", { items: ["VPP"] });
  assert.equal(read.effect.type, "call");
});

test("a tool answer is parsed, including a read-only refusal", () => {
  const ok = parseToolBody({
    result: {
      structuredContent: { results: [{ item: "VPP", value: 1.24 }] },
      content: [{ type: "text", text: "{\"results\":[]}" }],
    },
  });
  assert.equal(ok.ok, true);
  assert.equal(readMeasure(ok)?.VPP, 1.24);
  const refused = parseToolBody({
    result: { isError: true, content: [{ type: "text", text: "MCP is read only" }] },
  });
  assert.equal(refused.ok, false);
  assert.equal(refused.readOnly, true);
  const trace = readTrace({
    ok: true,
    data: { minmax: [[-0.6, 0.6], [0.6, 0.6]] },
    error: "",
    readOnly: false,
  });
  assert.deepEqual(trace.min, [-0.6, 0.6]);
  assert.deepEqual(trace.max, [0.6, 0.6]);
});

test("a poll keeps the last trace until the capture count changes", () => {
  const model = { ...initialModel(), link: "up" as const, captures: 3, traceMin: [1], traceMax: [1] };
  const same: PollSample = {
    link: "up",
    running: true,
    status: "AUTO",
    source: "CH1",
    captures: 3,
    vdiv: 0.5,
    sdiv: 1e-6,
    values: { VPP: 2 },
    traceMin: null,
    traceMax: null,
  };
  const next = applyPoll(model, same);
  assert.equal(next.vdiv, 0.5);
  assert.equal(next.values.VPP, 2);
  assert.deepEqual(next.traceMin, [1]);
  const down = applyPoll(next, { ...same, link: "down", vdiv: 9 });
  assert.equal(down.link, "down");
  assert.equal(down.vdiv, 0.5);
});

function client(result: ToolResult): ScopeClient {
  return {
    uiState: async () => null,
    tool: async () => result,
  };
}

test("confirm applies a scale, and a read-only scope changes nothing", async () => {
  const calls: string[] = [];
  const writing: ScopeClient = {
    uiState: async () => null,
    tool: async (name) => {
      calls.push(name);
      return { ok: true, data: {}, error: "", readOnly: false };
    },
  };
  let model = initialModel();
  model.focus = 3;
  model = reduceGesture(model, { type: "tap", source: "ring" }).model;
  model = reduceGesture(model, { type: "tap", source: "ring" }).model;
  const applied = await applyPending(writing, model);
  assert.deepEqual(calls, ["configure"]);
  assert.equal(applied.page, "scope");
  assert.equal(applied.pending, null);

  const refused = await applyPending(
    client({ ok: false, data: null, error: "MCP is read only", readOnly: true }),
    model,
  );
  assert.equal(refused.page, "confirm");
  assert.equal(refused.readOnly, true);
  assert.match(refused.note, /refused/i);
});
