// SPDX-License-Identifier: GPL-2.0-or-later

export type Intent =
  | { kind: "acquire"; action: "run" | "stop" | "single" }
  | { kind: "scale"; volts: number }
  | { kind: "time"; seconds: number }
  | { kind: "measure"; item: string; label: string }
  | { kind: "unknown"; text: string };

const WORDS: Record<string, number> = {
  one: 1,
  two: 2,
  three: 3,
  four: 4,
  five: 5,
  six: 6,
  seven: 7,
  eight: 8,
  nine: 9,
  ten: 10,
  eleven: 11,
  twelve: 12,
  twenty: 20,
  thirty: 30,
  forty: 40,
  fifty: 50,
  sixty: 60,
  seventy: 70,
  eighty: 80,
  ninety: 90,
  hundred: 100,
};

const MEASURES: { keys: string[]; item: string; label: string }[] = [
  {
    keys: ["frequency", "freq", "whats the frequency", "what is the frequency"],
    item: "FREQUENCY",
    label: "Frequency",
  },
  { keys: ["rise time", "rise"], item: "RTIME", label: "Rise time" },
  { keys: ["peak to peak", "peak-to-peak", "vpp"], item: "VPP", label: "Vpp" },
  { keys: ["period"], item: "PERIOD", label: "Period" },
  { keys: ["duty", "duty cycle"], item: "PDUTY", label: "Duty" },
  { keys: ["rms"], item: "VRMS", label: "RMS" },
];

function normalize(text: string): string {
  return text
    .toLowerCase()
    .replace(/['’?.,!]/g, "")
    .replace(/µ/g, "u")
    .replace(/\s+/g, " ")
    .trim();
}

function parseNumber(text: string): number | null {
  if (/^\d+(\.\d+)?$/.test(text)) return Number(text);
  if (text in WORDS) return WORDS[text];
  const parts = text.split(" ");
  if (parts.length === 2 && parts[0] in WORDS && parts[1] in WORDS) {
    const head = WORDS[parts[0]];
    const tail = WORDS[parts[1]];
    if (head >= 20 && head % 10 === 0 && tail < 10) return head + tail;
  }
  return null;
}

const UNIT_NAMES = "millivolts?|mv|volts?|v|microseconds?|us|nanoseconds?|ns|milliseconds?|ms|seconds?|s";
const UNIT = new RegExp(`^(.*?)(?:\\s+)(${UNIT_NAMES})(?:\\s+per\\s+division)?$`);

/** Turn a spoken or typed phrase into one scope action. Anything else is `unknown` and changes nothing. */
export function matchPhrase(text: string): Intent {
  const phrase = normalize(text);
  if (phrase === "stop" || phrase === "run" || phrase === "single") {
    return { kind: "acquire", action: phrase };
  }
  for (const row of MEASURES) {
    if (row.keys.includes(phrase)) return { kind: "measure", item: row.item, label: row.label };
  }
  const unit = UNIT.exec(phrase);
  if (unit) {
    const amount = parseNumber(unit[1].trim());
    const name = unit[2];
    if (amount !== null && amount > 0) {
      if (name === "mv" || name.startsWith("millivolt")) return { kind: "scale", volts: amount * 1e-3 };
      if (name === "v" || name.startsWith("volt")) return { kind: "scale", volts: amount };
      if (name === "ns" || name.startsWith("nanosecond")) return { kind: "time", seconds: amount * 1e-9 };
      if (name === "us" || name.startsWith("microsecond")) return { kind: "time", seconds: amount * 1e-6 };
      if (name === "ms" || name.startsWith("millisecond")) return { kind: "time", seconds: amount * 1e-3 };
      if (name === "s" || name.startsWith("second")) return { kind: "time", seconds: amount };
    }
  }
  return { kind: "unknown", text: text.trim() };
}
