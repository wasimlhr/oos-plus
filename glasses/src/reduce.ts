// SPDX-License-Identifier: GPL-2.0-or-later

import { decideAgent } from "./agent.ts";
import { CATALOG } from "./catalog.ts";
import { formatReading } from "./format.ts";
import type { Gesture } from "./gestures.ts";
import type { AcquireAction, GlanceModel, Page, Pending } from "./model.ts";
import { matchPhrase } from "./phrases.ts";
import { step125 } from "./scale.ts";

export type Effect =
  | { type: "none" }
  | { type: "apply" }
  | { type: "listen-start" }
  | { type: "listen-stop" }
  | { type: "call"; tool: string; args: Record<string, unknown> };

export interface Step {
  model: GlanceModel;
  effect: Effect;
}

const NONE: Effect = { type: "none" };
const SCOPE_LAST = 5;

function stay(model: GlanceModel, effect: Effect = NONE): Step {
  return { model, effect };
}

function go(model: GlanceModel, page: Page, extra: Partial<GlanceModel> = {}, effect: Effect = NONE): Step {
  return { model: { ...model, ...extra, page }, effect };
}

/** Ring and temple gestures. Temples change the page. The ring changes a reading or a knob. */
export function reduceGesture(model: GlanceModel, gesture: Gesture): Step {
  if (gesture.source === "right") return rightTemple(model, gesture);
  if (gesture.source === "left") return leftTemple(model, gesture);
  return ring(model, gesture);
}

function rightTemple(model: GlanceModel, gesture: Gesture): Step {
  if (gesture.type === "scroll-down") return cyclePage(model, 1);
  if (gesture.type === "scroll-up") return cyclePage(model, -1);
  return stay(model);
}

function leftTemple(model: GlanceModel, gesture: Gesture): Step {
  if (gesture.type === "tap" || gesture.type === "double-tap") return back(model);
  return stay(model);
}

function cyclePage(model: GlanceModel, dir: 1 | -1): Step {
  if (model.page === "confirm" || model.page === "ask") return stay(model);
  const next: Page = model.page === "scope" ? (dir > 0 ? "strip" : "scope") : dir > 0 ? "scope" : "strip";
  if (model.page === "strip" && dir < 0) return go(model, "scope");
  if (model.page === "scope" && dir < 0) return stay(model);
  return go(model, next);
}

function ring(model: GlanceModel, gesture: Gesture): Step {
  if (gesture.type === "long-press") {
    return go(model, "ask", {
      listening: true,
      returnPage: model.page === "ask" ? model.returnPage : model.page,
      heard: "",
      askLabel: "Listening",
      askValue: "",
      note: "",
    }, { type: "listen-start" });
  }
  if (gesture.type === "long-press-release") {
    return stay({ ...model, listening: false }, { type: "listen-stop" });
  }
  if (gesture.type === "scroll-down") return scroll(model, 1);
  if (gesture.type === "scroll-up") return scroll(model, -1);
  if (gesture.type === "double-tap") return back(model);
  if (gesture.type === "tap") return tap(model);
  return stay(model);
}

function scroll(model: GlanceModel, dir: 1 | -1): Step {
  if (model.page === "confirm" && model.pending) return stay({ ...model, pending: nudge(model.pending, dir) });
  if (model.page === "strip") {
    const listIndex = clamp(model.listIndex + dir, 0, CATALOG.length - 1);
    return stay({ ...model, listIndex });
  }
  if (model.page === "scope") return stay({ ...model, focus: clamp(model.focus + dir, 0, SCOPE_LAST) });
  return stay(model);
}

function nudge(pending: Pending, dir: 1 | -1): Pending {
  if (pending.kind === "scale" || pending.kind === "time") {
    const to = step125(pending.to, dir);
    return { ...pending, to };
  }
  if (pending.kind === "acquire") {
    const order: AcquireAction[] = ["run", "stop", "single"];
    const index = order.indexOf(pending.action);
    const next = order[(index + (dir > 0 ? 1 : order.length - 1)) % order.length];
    return { ...pending, action: next };
  }
  return pending;
}

function tap(model: GlanceModel): Step {
  if (model.page === "confirm") {
    if (model.readOnly || model.refused && model.readOnly) {
      return stay({
        ...model,
        refused: true,
        note: "The scope refused the write. Nothing changed.",
      });
    }
    return stay(model, { type: "apply" });
  }
  if (model.page === "strip") return pin(model, CATALOG[model.listIndex].item);
  if (model.page !== "scope") return stay(model);
  if (model.focus <= 2) return stay(model);
  if (model.focus === 3) {
    if (model.channel === null) {
      return stay({ ...model, note: "A reference keeps the scale of its record." });
    }
    return go(model, "confirm", {
      refused: false,
      note: "",
      pending: { kind: "scale", channel: model.channel, from: model.vdiv, to: step125(model.vdiv, 1) },
    });
  }
  if (model.focus === 4) {
    return go(model, "confirm", {
      refused: false,
      note: "",
      pending: { kind: "time", from: model.sdiv, to: step125(model.sdiv, 1) },
    });
  }
  return go(model, "confirm", {
    refused: false,
    note: "",
    pending: { kind: "acquire", action: model.running ? "stop" : "run" },
  });
}

function pin(model: GlanceModel, item: string): Step {
  const slot = model.focus <= 2 ? model.focus : 0;
  const rail: [string, string, string] = [model.rail[0], model.rail[1], model.rail[2]];
  rail[slot] = item;
  return go(model, "scope", { rail, focus: slot, note: "" });
}

function back(model: GlanceModel): Step {
  if (model.page === "confirm") {
    return go(model, "scope", { pending: null, refused: false, note: "" });
  }
  if (model.page === "strip" || model.page === "ask") {
    const page = model.page === "ask" ? model.returnPage : "scope";
    return go(model, page, { note: "" });
  }
  return stay(model);
}

/** A phrase from push-to-talk. A query is shown. A write waits on the confirm screen. */
export function applyPhrase(model: GlanceModel, text: string): Step {
  const phrase = text.trim();
  if (!phrase) return go(model, model.returnPage, { listening: false });
  const intent = matchPhrase(phrase);
  if (intent.kind === "unknown") {
    return go(model, "ask", {
      listening: false,
      heard: phrase,
      askLabel: "Heard",
      askValue: "",
      note: "Nothing was sent.",
    });
  }
  if (intent.kind === "measure") {
    const pinned = pin({ ...model, listening: false }, intent.item);
    const value = formatReading(intent.item, model.values[intent.item] ?? null);
    return go(pinned.model, "ask", { heard: phrase, askLabel: intent.label, askValue: value, note: "" });
  }
  if (intent.kind === "acquire") {
    return go(model, "confirm", {
      listening: false,
      refused: false,
      heard: phrase,
      note: "",
      pending: { kind: "acquire", action: intent.action },
    });
  }
  if (intent.kind === "scale") {
    if (model.channel === null) {
      return go(model, "ask", {
        listening: false,
        heard: phrase,
        askLabel: "Scale",
        askValue: "",
        note: "A reference keeps the scale of its record.",
      });
    }
    return go(model, "confirm", {
      listening: false,
      refused: false,
      heard: phrase,
      note: "",
      pending: { kind: "scale", channel: model.channel, from: model.vdiv, to: intent.volts },
    });
  }
  return go(model, "confirm", {
    listening: false,
    refused: false,
    heard: phrase,
    note: "",
    pending: { kind: "time", from: model.sdiv, to: intent.seconds },
  });
}

/** The optional agent. Off does nothing. A write uses the same confirm screen as a phrase. */
export function proposeAgent(model: GlanceModel, tool: string, args: Record<string, unknown>): Step {
  const decision = decideAgent(model.agent, model.readOnly, tool, args);
  if (decision === "off") return stay({ ...model, note: "The agent is off." });
  if (decision === "refused") {
    return go(model, "confirm", {
      refused: true,
      note: "The scope refused the write. Nothing changed.",
      pending: { kind: "tool", tool, args, summary: tool },
    });
  }
  if (decision === "confirm") {
    return go(model, "confirm", {
      refused: false,
      note: "",
      pending: { kind: "tool", tool, args, summary: tool },
    });
  }
  return stay(model, { type: "call", tool, args });
}

function clamp(value: number, lo: number, hi: number): number {
  return Math.max(lo, Math.min(hi, value));
}
