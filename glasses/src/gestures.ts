// SPDX-License-Identifier: GPL-2.0-or-later

/** Where a gesture came from. `preview` is the keyboard and the pointer on the host page. */
export type GestureSource = "ring" | "right" | "left" | "preview";

export type Gesture =
  | { type: "tap"; source: GestureSource }
  | { type: "double-tap"; source: GestureSource }
  | { type: "scroll-up"; source: GestureSource }
  | { type: "scroll-down"; source: GestureSource }
  | { type: "long-press"; source: GestureSource }
  | { type: "long-press-release"; source: GestureSource };

/**
 * Map a bridge system event to a gesture, keeping the source.
 * 1 is the right temple, 2 the ring, 3 the left temple. A missing source is handled as the ring,
 * which is the control that changes a reading. Long-press is kept; the display transport drops it.
 */
export function gestureFromBridge(eventType: number | undefined, eventSource: number | undefined): Gesture | null {
  const source = sourceFromCode(eventSource);
  switch (eventType) {
    case 0:
      return { type: "tap", source };
    case 1:
      return { type: "scroll-up", source };
    case 2:
      return { type: "scroll-down", source };
    case 3:
      return { type: "double-tap", source };
    case 9:
      return { type: "long-press", source };
    case 10:
      return { type: "long-press-release", source };
    default:
      return null;
  }
}

export function sourceFromCode(code: number | undefined): GestureSource {
  if (code === 1) return "right";
  if (code === 3) return "left";
  return "ring";
}
