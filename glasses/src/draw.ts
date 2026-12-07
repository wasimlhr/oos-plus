// SPDX-License-Identifier: GPL-2.0-or-later

import { gray, type GlyphRaster, type Screen } from "@gabrielevierti/glyph";
import { CATALOG } from "./catalog.ts";
import { formatReading, formatSi, readingLabel } from "./format.ts";
import type { GlanceModel, Pending } from "./model.ts";

const INK = gray.max;
const QUIET = gray.secondary;
const DIM = gray.tertiary;
const LINE = gray.border;
const HAIR = gray.hairline;

export function createScreens(read: () => GlanceModel): Screen[] {
  return [
    { name: "Scope", render: ({ g }) => paintScope(g, read()) },
    { name: "Measurements", render: ({ g }) => paintStrip(g, read()) },
    { name: "Ask", render: ({ g }) => paintAsk(g, read()) },
    { name: "Confirm", render: ({ g }) => paintConfirm(g, read()) },
  ];
}

function paintScope(g: GlyphRaster, model: GlanceModel): void {
  const status = model.link === "down" ? "NO LINK" : model.running ? "RUN" : model.status || "STOP";
  text(g, model.source, 16, 8, 13, model.focus === 5 ? DIM : QUIET);
  box(g, 52, 4, 76, 22, model.focus === 3);
  text(g, formatSi(model.vdiv, "V"), 56, 8, 13, INK, 600);
  box(g, 132, 4, 72, 22, model.focus === 4);
  text(g, formatSi(model.sdiv, "s"), 136, 8, 13, INK, 600);
  box(g, 210, 4, 78, 22, model.focus === 5);
  text(g, status, 214, 8, 13, DIM);
  grid(g);
  trace(g, model);
  g.line(426, 8, 426, 280, { stroke: HAIR, width: 1 });
  model.rail.forEach((item, index) => {
    const y = index * 96;
    g.roundRect({ x: 434, y: y + 8, width: 134, height: 80 }, 10, {
      stroke: model.focus === index ? INK : LINE,
      width: model.focus === index ? 1.75 : 1,
    });
    text(g, readingLabel(item, true), 448, y + 18, 12, DIM, 600);
    text(g, formatReading(item, model.values[item] ?? null), 448, y + 40, 20, INK, 700);
  });
}

function grid(g: GlyphRaster): void {
  for (let column = 0; column <= 10; column++) {
    const x = 18 + column * 39.2;
    g.line(x, 36, x, 276, { stroke: column === 5 ? LINE : HAIR, width: column === 5 ? 1 : 0.6 });
  }
  for (let row = 0; row <= 8; row++) {
    const y = 36 + row * 30;
    g.line(18, y, 410, y, { stroke: row === 4 ? LINE : HAIR, width: row === 4 ? 1 : 0.6 });
  }
}

function trace(g: GlyphRaster, model: GlanceModel): void {
  const count = Math.min(model.traceMin.length, model.traceMax.length);
  if (count < 2) return;
  let lo = Infinity;
  let hi = -Infinity;
  for (let i = 0; i < count; i++) {
    lo = Math.min(lo, model.traceMin[i]);
    hi = Math.max(hi, model.traceMax[i]);
  }
  if (!Number.isFinite(lo) || !Number.isFinite(hi)) return;
  if (hi - lo < 1e-15) {
    lo -= 1;
    hi += 1;
  }
  const pad = (hi - lo) * 0.08;
  lo -= pad;
  hi += pad;
  const left = 18;
  const width = 392;
  const top = 36;
  const height = 240;
  const yOf = (value: number) => top + height - ((value - lo) / (hi - lo)) * height;
  const points: { x: number; y: number }[] = [];
  for (let i = 0; i < count; i++) {
    const x = left + ((i + 0.5) / count) * width;
    const low = yOf(model.traceMin[i]);
    const high = yOf(model.traceMax[i]);
    if (Math.abs(high - low) > 0.5) g.line(x, low, x, high, { stroke: QUIET, width: 1.25 });
    points.push({ x, y: (low + high) / 2 });
  }
  g.polyline(points, { stroke: INK, width: 1.5, cap: "round", join: "round" });
}

function paintStrip(g: GlyphRaster, model: GlanceModel): void {
  text(g, `${model.source} MEASUREMENTS`, 20, 10, 12, DIM, 600);
  text(g, "on the lens", 470, 10, 12, DIM);
  CATALOG.forEach((row, index) => {
    const y = 36 + index * 30;
    const hot = index === model.listIndex;
    if (hot) g.roundRect({ x: 12, y, width: 552, height: 28 }, 8, { stroke: INK, width: 1.5 });
    text(g, row.label, 28, y + 6, 16, hot ? INK : QUIET, hot ? 700 : 500);
    text(g, formatReading(row.item, model.values[row.item] ?? null), 400, y + 6, 16, INK, 700, "right");
    const onLens = model.rail.includes(row.item);
    text(g, onLens ? "lens" : "", 548, y + 6, 12, DIM, 500, "right");
  });
}

function paintAsk(g: GlyphRaster, model: GlanceModel): void {
  const phrase = model.listening ? "listening" : model.heard || model.askLabel;
  const width = Math.min(520, Math.max(120, phrase.length * 8 + 28));
  g.roundRect({ x: (576 - width) / 2, y: 16, width, height: 28 }, 14, { stroke: LINE, width: 1.25 });
  text(g, phrase, 288, 22, 13, QUIET, 500, "center");
  text(g, model.askLabel.toUpperCase(), 36, 72, 13, DIM, 600);
  text(g, model.askValue || (model.listening ? "" : "—"), 36, 100, 44, INK, 700);
  if (model.listening) text(g, "Release to send the phrase.", 36, 230, 13, DIM);
  else if (model.note) text(g, model.note, 36, 230, 13, DIM);
  else text(g, "A reading changes nothing on the scope.", 36, 230, 13, DIM);
}

function paintConfirm(g: GlyphRaster, model: GlanceModel): void {
  const pending = model.pending;
  text(g, pendingTitle(pending), 36, 36, 13, DIM, 600);
  if (pending && (pending.kind === "scale" || pending.kind === "time")) {
    const unit = pending.kind === "scale" ? "V" : "s";
    text(g, formatSi(pending.from, unit), 36, 78, 36, QUIET, 700);
    text(g, "to", 250, 90, 18, DIM);
    text(g, formatSi(pending.to, unit), 290, 78, 36, INK, 700);
  } else if (pending && pending.kind === "acquire") {
    text(g, pending.action.toUpperCase(), 36, 78, 44, INK, 700);
  } else if (pending && pending.kind === "tool") {
    text(g, pending.summary, 36, 78, 36, INK, 700);
  }
  g.roundRect({ x: 36, y: 168, width: 504, height: 84 }, 12, { stroke: LINE, width: 1 });
  if (model.refused) {
    text(g, "Refused", 56, 186, 16, INK, 600);
    text(g, model.note || "Nothing changed.", 56, 214, 13, DIM);
  } else {
    text(g, "Tap the ring to apply", 56, 186, 16, INK, 600);
    text(g, "Double-tap leaves the scope as it is. Scroll steps the value.", 56, 214, 13, DIM);
  }
}

function pendingTitle(pending: Pending | null): string {
  if (!pending) return "CONFIRM";
  if (pending.kind === "scale") return "SCALE";
  if (pending.kind === "time") return "TIME BASE";
  if (pending.kind === "acquire") return "ACQUIRE";
  return pending.tool.toUpperCase();
}

function box(g: GlyphRaster, x: number, y: number, width: number, height: number, hot: boolean): void {
  if (!hot) return;
  g.roundRect({ x, y, width, height }, 6, { stroke: INK, width: 1.5 });
}

function text(
  g: GlyphRaster,
  value: string,
  x: number,
  y: number,
  size: number,
  level: number,
  weight: number = 500,
  align: "left" | "center" | "right" = "left",
): void {
  g.text(value, x, y, { size, weight }, level, align, "top");
}
