// SPDX-License-Identifier: GPL-2.0-or-later

import { defineConfig } from "vite";

// The preview server forwards the scope's web remote so the page can stay on one origin.
// The scope program itself is unchanged and sends no cross-origin header.
export default defineConfig({
  server: {
    proxy: {
      "/mcp": "http://127.0.0.1:8080",
      "/ui-state": "http://127.0.0.1:8080",
    },
  },
});
