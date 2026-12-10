// SPDX-License-Identifier: GPL-2.0-or-later

export type Page = "scope" | "strip" | "ask" | "confirm";

export type AcquireAction = "run" | "stop" | "single";

export type Pending =
  | { kind: "scale"; channel: number; from: number; to: number }
  | { kind: "time"; from: number; to: number }
  | { kind: "acquire"; action: AcquireAction }
  | { kind: "tool"; tool: string; args: Record<string, unknown>; summary: string };

export interface GlanceModel {
  link: "down" | "up";
  /** The scope answered a write with its read-only mode. Further writes are not sent. */
  readOnly: boolean;
  /** The confirm screen is showing a write the scope refused. */
  refused: boolean;
  running: boolean;
  status: string;
  source: string;
  /** Analog channel of `source`, or null for a reference. */
  channel: number | null;
  vdiv: number;
  sdiv: number;
  captures: number;
  /** 0..2 readings, 3 volts per division, 4 seconds per division, 5 run or stop. */
  focus: number;
  rail: [string, string, string];
  values: Record<string, number | null>;
  traceMin: number[];
  traceMax: number[];
  listIndex: number;
  page: Page;
  /** Page to restore when a push-to-talk release has no phrase. */
  returnPage: Page;
  pending: Pending | null;
  heard: string;
  askLabel: string;
  askValue: string;
  listening: boolean;
  agent: boolean;
  note: string;
}

const CYCLES = 2;
const BUCKETS = 80;

/** A 1 MHz, 1.24 V square, two cycles, so the layout is readable before a scope answers. */
function illustrativeTrace(): { min: number[]; max: number[] } {
  const min: number[] = [];
  const max: number[] = [];
  const high = 0.62;
  for (let i = 0; i < BUCKETS; i++) {
    const u = (i / BUCKETS) * CYCLES;
    const frac = u % 1;
    const edge = frac < 0.04 || (frac > 0.5 && frac < 0.54);
    if (edge) {
      min.push(-high);
      max.push(high);
    } else if (frac < 0.5) {
      min.push(high);
      max.push(high);
    } else {
      min.push(-high);
      max.push(-high);
    }
  }
  return { min, max };
}

export function initialModel(): GlanceModel {
  const trace = illustrativeTrace();
  return {
    link: "down",
    readOnly: false,
    refused: false,
    running: false,
    status: "STOP",
    source: "CH1",
    channel: 1,
    vdiv: 0.2,
    sdiv: 200e-9,
    captures: -1,
    focus: 0,
    rail: ["VPP", "FREQUENCY", "RTIME"],
    values: {
      VPP: 1.24,
      FREQUENCY: 1e6,
      RTIME: 18.2e-9,
      PERIOD: 1e-6,
      PDUTY: 50,
      VRMS: 0.62,
      VMAX: 0.62,
      VMIN: -0.62,
    },
    traceMin: trace.min,
    traceMax: trace.max,
    listIndex: 0,
    page: "scope",
    returnPage: "scope",
    pending: null,
    heard: "",
    askLabel: "",
    askValue: "",
    listening: false,
    agent: false,
    note: "",
  };
}

/** `CH1` and `CHAN1` are channel 1. `R1` is a reference and has no volts-per-division knob. */
export function channelOf(source: string): number | null {
  const match = /^(?:CH|CHAN)(\d)$/i.exec(source.trim());
  if (!match) return null;
  const n = Number(match[1]);
  return n >= 1 && n <= 4 ? n : null;
}

/** The source token the MCP tools take. */
export function mcpSource(source: string): string {
  const channel = channelOf(source);
  if (channel !== null) return `CHAN${channel}`;
  const ref = /^R(\d+)$/i.exec(source.trim());
  if (ref) return `R${ref[1]}`;
  return "CHAN1";
}
