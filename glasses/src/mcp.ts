// SPDX-License-Identifier: GPL-2.0-or-later

export interface ToolResult {
  ok: boolean;
  data: Record<string, unknown> | null;
  error: string;
  readOnly: boolean;
}

export interface ScopeClient {
  uiState(): Promise<unknown>;
  tool(name: string, args: Record<string, unknown>): Promise<ToolResult>;
}

export interface FetchLike {
  (url: string, init?: { method?: string; headers?: Record<string, string>; body?: string }): Promise<{
    ok: boolean;
    json(): Promise<unknown>;
  }>;
}

export function parseToolBody(body: unknown): ToolResult {
  if (!body || typeof body !== "object") return failed("Empty answer.");
  const message = body as Record<string, unknown>;
  if (message.error && typeof message.error === "object") {
    const text = String((message.error as { message?: unknown }).message ?? "The call failed.");
    return { ok: false, data: null, error: text, readOnly: /read only/i.test(text) };
  }
  const result = message.result;
  if (!result || typeof result !== "object") return failed("No result.");
  const row = result as Record<string, unknown>;
  const text = textOf(row);
  const data = asRecord(row.structuredContent) ?? parseJson(text);
  const readOnly = /read only/i.test(text);
  if (row.isError === true) return { ok: false, data, error: text || "The call failed.", readOnly };
  return { ok: true, data, error: "", readOnly: false };
}

function failed(error: string): ToolResult {
  return { ok: false, data: null, error, readOnly: false };
}

function textOf(result: Record<string, unknown>): string {
  const content = result.content;
  if (!Array.isArray(content) || content.length === 0) return "";
  const first = content[0];
  if (!first || typeof first !== "object") return "";
  const text = (first as { text?: unknown }).text;
  return typeof text === "string" ? text : "";
}

function asRecord(value: unknown): Record<string, unknown> | null {
  if (!value || typeof value !== "object" || Array.isArray(value)) return null;
  return value as Record<string, unknown>;
}

function parseJson(text: string): Record<string, unknown> | null {
  if (!text.startsWith("{")) return null;
  try {
    return asRecord(JSON.parse(text));
  } catch {
    return null;
  }
}

/** JSON-RPC client for `POST /mcp` and `GET /ui-state`. `base` is empty when the preview server proxies them. */
export function createClient(base: string, fetchImpl: FetchLike): ScopeClient {
  let id = 0;
  const root = base.replace(/\/$/, "");
  return {
    async uiState() {
      const response = await fetchImpl(`${root}/ui-state`);
      if (!response.ok) return null;
      return response.json();
    },
    async tool(name, args) {
      id += 1;
      const response = await fetchImpl(`${root}/mcp`, {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({
          jsonrpc: "2.0",
          id,
          method: "tools/call",
          params: { name, arguments: args },
        }),
      });
      let body: unknown = null;
      try {
        body = await response.json();
      } catch {
        return failed("The scope did not answer JSON.");
      }
      return parseToolBody(body);
    },
  };
}
