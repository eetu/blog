import adapter from "@sveltejs/adapter-static";
import { sveltekit } from "@sveltejs/kit/vite";
import { defineConfig } from "vite";

const BACKEND = "http://127.0.0.1:3010";

export default defineConfig({
  plugins: [
    sveltekit({
      compilerOptions: {
        runes: ({ filename }) =>
          filename.split(/[/\\]/).includes("node_modules") ? undefined : true,
      },
      // A pure SPA: the backend serves dist/ and answers every unknown path with
      // index.html.
      adapter: adapter({ pages: "dist", assets: "dist", fallback: "index.html" }),
    }),
  ],
  server: {
    proxy: Object.fromEntries(
      ["/api", "/auth", "/oauth", "/mcp", "/.well-known", "/status"].map((path) => [path, BACKEND]),
    ),
  },
});
