// SPDX-License-Identifier: GPL-2.0-or-later

/** Measurement items the glance asks for, in list order. Names are the interpreter's. */
export const CATALOG: { item: string; label: string; short: string }[] = [
  { item: "VPP", label: "Vpp", short: "Vpp" },
  { item: "FREQUENCY", label: "Frequency", short: "Freq" },
  { item: "RTIME", label: "Rise time", short: "Rise" },
  { item: "PERIOD", label: "Period", short: "Period" },
  { item: "PDUTY", label: "Duty", short: "Duty" },
  { item: "VRMS", label: "RMS", short: "RMS" },
  { item: "VMAX", label: "Max", short: "Max" },
  { item: "VMIN", label: "Min", short: "Min" },
];

export function catalogEntry(item: string): { item: string; label: string; short: string } | undefined {
  const key = item.toUpperCase();
  return CATALOG.find((row) => row.item === key);
}
