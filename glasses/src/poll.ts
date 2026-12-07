// SPDX-License-Identifier: GPL-2.0-or-later

import { CATALOG } from "./catalog.ts";
import type { ScopeClient, ToolResult } from "./mcp.ts";
import { channelOf, mcpSource, type GlanceModel } from "./model.ts";

export interface PollSample {
  link: "down" | "up";
  running: boolean | null;
  status: string | null;
  source: string | null;
  captures: number | null;
  vdiv: number | null;
  sdiv: number | null;
  values: Record<string, number | null> | null;
  traceMin: number[] | null;
  traceMax: number[] | null;
}

export function emptySample(): PollSample {
  return {
    link: "down",
    running: null,
    status: null,
    source: null,
    captures: null,
    vdiv: null,
    sdiv: null,
    values: null,
    traceMin: null,
    traceMax: null,
  };
}

export function applyPoll(model: GlanceModel, sample: PollSample): GlanceModel {
  if (sample.link === "down") return { ...model, link: "down" };
  const source = sample.source ?? model.source;
  const next: GlanceModel = {
    ...model,
    link: "up",
    running: sample.running ?? model.running,
    status: sample.status ?? model.status,
    source,
    channel: channelOf(source),
    captures: sample.captures ?? model.captures,
    vdiv: sample.vdiv ?? model.vdiv,
    sdiv: sample.sdiv ?? model.sdiv,
    values: sample.values ? { ...model.values, ...sample.values } : model.values,
  };
  if (sample.traceMin && sample.traceMax && sample.traceMin.length > 0) {
    next.traceMin = sample.traceMin;
    next.traceMax = sample.traceMax;
  }
  return next;
}

/** One pass: state, the catalog of readings, and a trace only when the capture count changes. */
export async function gather(client: ScopeClient, model: GlanceModel): Promise<PollSample> {
  const sample = emptySample();
  try {
    const source = mcpSource(model.source);
    const [ui, state, measured] = await Promise.all([
      client.uiState(),
      client.tool("scope_state", {}),
      client.tool("measure", { items: CATALOG.map((row) => row.item), source }),
    ]);
    if (!readUi(ui, sample) || !state.ok) return emptySample();
    sample.link = "up";
    readScales(state, sample, channelOf(sample.source ?? model.source) ?? model.channel);
    if (measured.ok) sample.values = readMeasure(measured);
    const captures = sample.captures;
    if (captures !== null && captures !== model.captures) {
      const wave = await client.tool("waveform", {
        source: mcpSource(sample.source ?? source),
        record: "screen",
        points: 80,
        inline: 80,
      });
      if (wave.ok) {
        const trace = readTrace(wave);
        sample.traceMin = trace.min;
        sample.traceMax = trace.max;
      }
    }
    return sample;
  } catch {
    return emptySample();
  }
}

function readUi(body: unknown, sample: PollSample): boolean {
  if (!body || typeof body !== "object") return false;
  const row = body as Record<string, unknown>;
  if (typeof row.source === "string") sample.source = row.source;
  if (typeof row.status === "string") sample.status = row.status;
  if (typeof row.running === "boolean") sample.running = row.running;
  if (typeof row.captures === "number" && Number.isFinite(row.captures)) sample.captures = row.captures;
  return true;
}

function readScales(result: ToolResult, sample: PollSample, channel: number | null): void {
  const data = result.data;
  if (!data) return;
  const timebase = data.timebase;
  if (timebase && typeof timebase === "object") {
    const scale = (timebase as { scale?: unknown }).scale;
    if (typeof scale === "number" && Number.isFinite(scale)) sample.sdiv = scale;
  }
  if (channel === null || !Array.isArray(data.channels)) return;
  for (const row of data.channels) {
    if (!row || typeof row !== "object") continue;
    const item = row as { channel?: unknown; scale?: unknown };
    if (item.channel === channel && typeof item.scale === "number" && Number.isFinite(item.scale)) {
      sample.vdiv = item.scale;
    }
  }
}

export function readMeasure(result: ToolResult): Record<string, number | null> | null {
  const results = result.data?.results;
  if (!Array.isArray(results)) return null;
  const values: Record<string, number | null> = {};
  for (const row of results) {
    if (!row || typeof row !== "object") continue;
    const item = (row as { item?: unknown }).item;
    const value = (row as { value?: unknown }).value;
    if (typeof item !== "string") continue;
    values[item.toUpperCase()] = typeof value === "number" && Number.isFinite(value) ? value : null;
  }
  return values;
}

export function readTrace(result: ToolResult): { min: number[]; max: number[] } {
  const data = result.data;
  const min: number[] = [];
  const max: number[] = [];
  const pairs = data?.minmax;
  if (Array.isArray(pairs)) {
    for (const pair of pairs) {
      if (!Array.isArray(pair) || pair.length < 2) continue;
      const lo = pair[0];
      const hi = pair[1];
      if (typeof lo === "number" && typeof hi === "number") {
        min.push(lo);
        max.push(hi);
      }
    }
    return { min, max };
  }
  const samples = data?.samples;
  if (Array.isArray(samples)) {
    for (const sample of samples) {
      if (typeof sample === "number" && Number.isFinite(sample)) {
        min.push(sample);
        max.push(sample);
      }
    }
  }
  return { min, max };
}
