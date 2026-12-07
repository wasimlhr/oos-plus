// SPDX-License-Identifier: GPL-2.0-or-later

import { TILE_HERO, type GlyphApp } from "@gabrielevierti/glyph";
import { gestureFromBridge, type Gesture } from "./gestures.ts";

let mic: ((on: boolean) => Promise<unknown>) | null = null;

/** Open or close the microphone. No effect until a bridge is attached. */
export async function setMic(on: boolean): Promise<void> {
  if (!mic) return;
  try {
    await mic(on);
  } catch {
    // The bridge can refuse the microphone. The phrase box still works.
  }
}

/**
 * Attach the display transport and the gesture stream when the page is running inside the
 * companion bridge. The browser preview has no bridge and keeps drawing locally.
 * Returns false when there is nothing to attach.
 */
export async function attachBridge(
  app: GlyphApp,
  onGesture: (gesture: Gesture) => void,
  onPcm: (pcm: Uint8Array, role: string) => void,
): Promise<boolean> {
  const host = window as unknown as { flutter_inappwebview?: unknown };
  if (!host.flutter_inappwebview) return false;
  try {
    const sdk = await import("@evenrealities/even_hub_sdk");
    const runtime = await import("@gabrielevierti/glyph/runtime");
    const bridge = await sdk.waitForEvenAppBridge();
    const transport = new runtime.GlyphRuntime({ bridge, tileLayout: TILE_HERO });
    await transport.start();
    app.attachRuntime(transport);
    mic = (on) => bridge.audioControl(on);
    bridge.onEvenHubEvent((event) => {
      const sys = event.sysEvent;
      if (sys) {
        const gesture = gestureFromBridge(sys.eventType, sys.eventSource);
        if (gesture) onGesture(gesture);
      }
      const audio = event.audioEvent;
      if (audio?.audioPcm && audio.speakerRole !== "other") onPcm(audio.audioPcm, audio.speakerRole ?? "unknown");
    });
    return true;
  } catch {
    mic = null;
    return false;
  }
}
