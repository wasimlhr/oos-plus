// SPDX-License-Identifier: GPL-2.0-or-later

import { catalogEntry } from "./catalog.ts";

const PREFIX: { exp: number; mark: string }[] = [
  { exp: -12, mark: "p" },
  { exp: -9, mark: "n" },
  { exp: -6, mark: "µ" },
  { exp: -3, mark: "m" },
  { exp: 0, mark: "" },
  { exp: 3, mark: "k" },
  { exp: 6, mark: "M" },
  { exp: 9, mark: "G" },
];

/** Three significant figures and an SI prefix, for a value in base units (V, s, Hz). */
export function formatSi(value: number, unit: string): string {
  if (!Number.isFinite(value)) return "—";
  const sign = value < 0 ? "-" : "";
  const abs = Math.abs(value);
  if (abs === 0) return `0 ${unit}`;
  const raw = Math.floor(Math.log10(abs) / 3) * 3;
  const exp = Math.max(-12, Math.min(9, raw));
  const mantissa = abs / 10 ** exp;
  const mark = PREFIX.find((row) => row.exp === exp)?.mark ?? "";
  const digits = Number(mantissa.toPrecision(3)).toString();
  return `${sign}${digits} ${mark}${unit}`;
}

/** Duty is a percent when the interpreter returns one, and a ratio when it is at most 1. */
export function formatDuty(value: number): string {
  if (!Number.isFinite(value)) return "—";
  const percent = Math.abs(value) <= 1 ? value * 100 : value;
  return `${Number(percent.toPrecision(3))}%`;
}

const UNIT: Record<string, string> = {
  VPP: "V",
  VMAX: "V",
  VMIN: "V",
  VRMS: "V",
  FREQUENCY: "Hz",
  RTIME: "s",
  PERIOD: "s",
};

export function formatReading(item: string, value: number | null): string {
  if (value === null || !Number.isFinite(value)) return "—";
  const key = item.toUpperCase();
  if (key === "PDUTY") return formatDuty(value);
  const unit = UNIT[key];
  if (!unit) return Number(value.toPrecision(4)).toString();
  return formatSi(value, unit);
}

export function readingLabel(item: string, short: boolean): string {
  const row = catalogEntry(item);
  if (!row) return item;
  return short ? row.short : row.label;
}
