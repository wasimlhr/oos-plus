// SPDX-License-Identifier: GPL-2.0-or-later

/** Tools that only read. Anything else, including an unknown name, waits for a confirm. */
const READ_TOOLS = new Set([
  "measure",
  "scope_state",
  "waveform",
  "decode_results",
  "errors",
  "scpi_reference",
  "table",
  "screenshot",
]);

export type AgentDecision = "off" | "call" | "confirm" | "refused";

export function toolWrites(name: string, args: Record<string, unknown>): boolean {
  if (READ_TOOLS.has(name)) return false;
  if (name === "scpi") return !scpiIsQuery(args);
  return true;
}

function commandQueries(part: string): boolean {
  const header = part.trim().split(/\s+/)[0] ?? "";
  return header.endsWith("?");
}

function scpiIsQuery(args: Record<string, unknown>): boolean {
  const messages: string[] = [];
  if (typeof args.command === "string") messages.push(args.command);
  if (Array.isArray(args.commands)) {
    for (const line of args.commands) {
      if (typeof line === "string") messages.push(line);
    }
  }
  if (messages.length === 0) return false;
  return messages.every((message) => {
    const parts = message
      .split(";")
      .map((part) => part.trim())
      .filter((part) => part.length > 0);
    return parts.length > 0 && parts.every(commandQueries);
  });
}

/**
 * The agent is off until the owner turns it on. A write still stops on the confirm screen.
 * Once the scope has refused a write, further writes are refused here and are not sent.
 */
export function decideAgent(
  enabled: boolean,
  readOnly: boolean,
  tool: string,
  args: Record<string, unknown>,
): AgentDecision {
  if (!enabled) return "off";
  if (!toolWrites(tool, args)) return "call";
  if (readOnly) return "refused";
  return "confirm";
}
