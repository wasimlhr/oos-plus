// SPDX-License-Identifier: GPL-2.0-or-later

import { GlyphApp, TILE_HERO } from "@gabrielevierti/glyph";
import { performRead, applyPending } from "./apply.ts";
import { attachBridge, setMic } from "./bridge.ts";
import { createScreens } from "./draw.ts";
import type { Gesture } from "./gestures.ts";
import { createClient } from "./mcp.ts";
import { initialModel, type Page } from "./model.ts";
import { gather, applyPoll } from "./poll.ts";
import { applyPhrase, proposeAgent, reduceGesture, type Effect } from "./reduce.ts";

const PAGE_NAME: Record<Page, string> = {
  scope: "Scope",
  strip: "Measurements",
  ask: "Ask",
  confirm: "Confirm",
};

interface GlanceHost {
  glanceTranscribe?: (pcm: Uint8Array) => Promise<string>;
}

const canvas = document.querySelector<HTMLCanvasElement>("#lens");
const status = document.querySelector<HTMLElement>("#status");
const phrase = document.querySelector<HTMLInputElement>("#phrase");
const agentBox = document.querySelector<HTMLInputElement>("#agent");
const toolBox = document.querySelector<HTMLInputElement>("#tool");
const argsBox = document.querySelector<HTMLInputElement>("#args");
const talk = document.querySelector<HTMLButtonElement>("#talk");
const sendAgent = document.querySelector<HTMLButtonElement>("#send-agent");

let model = initialModel();
const params = new URLSearchParams(location.search);
const client = createClient(params.get("scope") ?? "", fetch);
let pcm: Uint8Array[] = [];
let polling = false;

const app = new GlyphApp({
  screens: createScreens(() => model),
  tileLayout: TILE_HERO,
  surface: "outline",
  motion: "off",
  supersample: 2,
  fps: 10,
  onPaint(levels) {
    if (canvas) blit(levels, canvas);
  },
});

function sync(): void {
  const name = PAGE_NAME[model.page];
  if (app.screen.name !== name) app.goto(name, { transition: "none" });
  app.invalidate();
  if (status) {
    const link = model.link === "up" ? model.source : "no scope";
    status.textContent = `${link} · ${model.note || model.status}`;
  }
  if (agentBox) agentBox.checked = model.agent;
}

function dispatch(gesture: Gesture): void {
  const step = reduceGesture(model, gesture);
  model = step.model;
  sync();
  void runEffect(step.effect);
}

async function runEffect(effect: Effect): Promise<void> {
  if (effect.type === "listen-start") {
    pcm = [];
    await setMic(true);
    return;
  }
  if (effect.type === "listen-stop") {
    await setMic(false);
    let text = phrase?.value ?? "";
    const transcribe = (window as unknown as GlanceHost).glanceTranscribe;
    if (transcribe && pcm.length > 0) {
      try {
        text = await transcribe(concat(pcm));
      } catch {
        // Keep the text in the phrase box.
      }
    }
    pcm = [];
    const step = applyPhrase(model, text);
    model = step.model;
    if (phrase) phrase.value = "";
    sync();
    return;
  }
  if (effect.type === "apply") {
    model = await applyPending(client, model);
    sync();
    void poll();
    return;
  }
  if (effect.type === "call") {
    model = await performRead(client, model, effect.tool, effect.args);
    sync();
  }
}

async function poll(): Promise<void> {
  if (polling) return;
  polling = true;
  try {
    const sample = await gather(client, model);
    model = applyPoll(model, sample);
    sync();
  } finally {
    polling = false;
  }
}

function onKey(event: KeyboardEvent): void {
  if (event.target instanceof HTMLInputElement || event.target instanceof HTMLTextAreaElement) return;
  if (event.key === "ArrowDown") {
    event.preventDefault();
    dispatch({ type: "scroll-down", source: "preview" });
  } else if (event.key === "ArrowUp") {
    event.preventDefault();
    dispatch({ type: "scroll-up", source: "preview" });
  } else if (event.key === "Enter") {
    dispatch({ type: "tap", source: "preview" });
  } else if (event.key === "Backspace") {
    event.preventDefault();
    dispatch({ type: "double-tap", source: "preview" });
  } else if (event.key === " " && !event.repeat) {
    event.preventDefault();
    dispatch({ type: "long-press", source: "preview" });
  } else if (event.key === "]" || event.key === "PageDown") {
    dispatch({ type: "scroll-down", source: "right" });
  } else if (event.key === "[") {
    dispatch({ type: "tap", source: "left" });
  }
}

function onKeyUp(event: KeyboardEvent): void {
  if (event.key === " " && !(event.target instanceof HTMLInputElement)) releaseTalk();
}

canvas?.addEventListener("click", () => dispatch({ type: "tap", source: "preview" }));
canvas?.addEventListener("contextmenu", (event) => {
  event.preventDefault();
  dispatch({ type: "double-tap", source: "preview" });
});
canvas?.addEventListener(
  "wheel",
  (event) => {
    event.preventDefault();
    dispatch({ type: event.deltaY > 0 ? "scroll-down" : "scroll-up", source: "preview" });
  },
  { passive: false },
);
window.addEventListener("keydown", onKey);
window.addEventListener("keyup", onKeyUp);

function releaseTalk(): void {
  if (model.listening) dispatch({ type: "long-press-release", source: "preview" });
}

talk?.addEventListener("pointerdown", (event) => {
  event.preventDefault();
  dispatch({ type: "long-press", source: "preview" });
});
talk?.addEventListener("pointerup", () => releaseTalk());
talk?.addEventListener("pointerleave", () => releaseTalk());

agentBox?.addEventListener("change", () => {
  model = { ...model, agent: agentBox.checked, note: agentBox.checked ? "" : model.note };
  sync();
});

sendAgent?.addEventListener("click", () => {
  let args: Record<string, unknown> = {};
  try {
    const parsed: unknown = JSON.parse(argsBox?.value || "{}");
    if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) args = parsed as Record<string, unknown>;
  } catch {
    model = { ...model, note: "Arguments are not JSON." };
    sync();
    return;
  }
  const step = proposeAgent(model, (toolBox?.value || "measure").trim(), args);
  model = step.model;
  sync();
  void runEffect(step.effect);
});

function blit(levels: Uint8Array, target: HTMLCanvasElement): void {
  const ctx = target.getContext("2d");
  if (!ctx) return;
  const width = 576;
  const height = 288;
  const count = width * height;
  if (levels.length < count) return;
  let peak = 0;
  for (let i = 0; i < count; i += 200) if (levels[i] > peak) peak = levels[i];
  const gain = peak > 15 ? 1 : 17;
  const image = ctx.createImageData(width, height);
  const data = image.data;
  for (let i = 0; i < count; i++) {
    const y = Math.max(0, Math.min(255, Math.round((levels[i] ?? 0) * gain)));
    const offset = i * 4;
    data[offset] = 0;
    data[offset + 1] = y;
    data[offset + 2] = y >> 2;
    data[offset + 3] = 255;
  }
  ctx.putImageData(image, 0, 0);
}

function concat(parts: Uint8Array[]): Uint8Array {
  let length = 0;
  for (const part of parts) length += part.length;
  const out = new Uint8Array(length);
  let offset = 0;
  for (const part of parts) {
    out.set(part, offset);
    offset += part.length;
  }
  return out;
}

app.start();
sync();
void poll();
window.setInterval(() => void poll(), 500);
void attachBridge(
  app,
  (gesture) => dispatch(gesture),
  (chunk) => {
    if (model.listening) pcm.push(chunk);
  },
);
