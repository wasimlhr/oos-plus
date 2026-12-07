// SPDX-License-Identifier: GPL-2.0-or-later

import { formatReading } from "./format.ts";
import type { ScopeClient, ToolResult } from "./mcp.ts";
import type { GlanceModel } from "./model.ts";

const REFUSED = "The scope refused the write. Nothing changed.";

/** Send the pending confirm. A refusal stays on the confirm screen and leaves the scope as it was. */
export async function applyPending(client: ScopeClient, model: GlanceModel): Promise<GlanceModel> {
  const pending = model.pending;
  if (!pending) return model;
  if (model.readOnly) {
    return { ...model, refused: true, note: REFUSED };
  }
  let result: ToolResult;
  try {
    if (pending.kind === "scale") {
      result = await client.tool("configure", { channels: [{ channel: pending.channel, scale: pending.to }] });
    } else if (pending.kind === "time") {
      result = await client.tool("configure", { timebase: { scale: pending.to } });
    } else if (pending.kind === "acquire") {
      result = await client.tool("acquire", { action: pending.action });
    } else {
      result = await client.tool(pending.tool, pending.args);
    }
  } catch {
    return { ...model, refused: true, note: "The scope did not answer." };
  }
  if (!result.ok) {
    return {
      ...model,
      readOnly: model.readOnly || result.readOnly,
      refused: true,
      note: result.readOnly ? REFUSED : result.error || "The scope refused the change.",
    };
  }
  return { ...model, pending: null, refused: false, page: "scope", note: "" };
}

/** A read the agent is allowed to make at once. The answer is one line on the ask screen. */
export async function performRead(
  client: ScopeClient,
  model: GlanceModel,
  tool: string,
  args: Record<string, unknown>,
): Promise<GlanceModel> {
  let result: ToolResult;
  try {
    result = await client.tool(tool, args);
  } catch {
    result = { ok: false, data: null, error: "The scope did not answer.", readOnly: false };
  }
  const shown = result.ok ? summarize(tool, result.data) : { label: tool, value: result.error || "The call failed." };
  return {
    ...model,
    page: "ask",
    returnPage: model.page === "ask" ? model.returnPage : model.page,
    heard: tool,
    askLabel: shown.label,
    askValue: shown.value,
    note: result.ok ? "" : shown.value,
  };
}

function summarize(tool: string, data: Record<string, unknown> | null): { label: string; value: string } {
  if (tool === "measure" && data && Array.isArray(data.results)) {
    const first = data.results[0];
    if (first && typeof first === "object") {
      const item = String((first as { item?: unknown }).item ?? "measure");
      const value = (first as { value?: unknown }).value;
      const number = typeof value === "number" && Number.isFinite(value) ? value : null;
      return { label: item, value: formatReading(item, number) };
    }
  }
  if (tool === "scope_state" && data && data.trigger && typeof data.trigger === "object") {
    const status = (data.trigger as { status?: unknown }).status;
    return { label: "Trigger", value: typeof status === "string" ? status : "—" };
  }
  if (tool === "waveform" && data && data.stats && typeof data.stats === "object") {
    const vpp = (data.stats as { vpp?: unknown }).vpp;
    return { label: "Vpp", value: typeof vpp === "number" ? formatReading("VPP", vpp) : "—" };
  }
  return { label: tool, value: "ok" };
}
