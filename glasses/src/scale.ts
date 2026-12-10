// SPDX-License-Identifier: GPL-2.0-or-later

const MANTISSA = [1, 2, 5];

/**
 * One step on the 1-2-5 sequence scopes use for volts per division and seconds per division.
 * `dir` 1 is coarser (a larger value). `dir` -1 is finer.
 */
export function step125(value: number, dir: 1 | -1): number {
  if (!(value > 0) || !Number.isFinite(value)) return dir > 0 ? 1 : 0.1;
  const exp = Math.floor(Math.log10(value));
  const base = value / 10 ** exp;
  let index = 0;
  let best = Infinity;
  for (let i = 0; i < MANTISSA.length; i++) {
    const distance = Math.abs(MANTISSA[i] - base);
    if (distance < best) {
      best = distance;
      index = i;
    }
  }
  let next = index + dir;
  let exponent = exp;
  if (next >= MANTISSA.length) {
    next = 0;
    exponent += 1;
  } else if (next < 0) {
    next = MANTISSA.length - 1;
    exponent -= 1;
  }
  return MANTISSA[next] * 10 ** exponent;
}
