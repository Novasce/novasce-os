import { defineConfig } from "@playwright/test";

const raiz = new URL("../..", import.meta.url).pathname;

export default defineConfig({
  testDir: ".",
  // Os testes não dividem nada entre si: rodam ao mesmo tempo.
  fullyParallel: true,
  use: { viewport: { width: 1060, height: 576 } },
  webServer: [
    { command: "npm exec -w apps/comecar -- vite --port 4310 --strictPort", cwd: raiz, url: "http://localhost:4310", env: { VITE_PONTE: "falsa" } },
    { command: "npm exec -w apps/ajuda -- vite --port 4311 --strictPort", cwd: raiz, url: "http://localhost:4311", env: { VITE_PONTE: "falsa" } },
    { command: "npm exec -w apps/preparar -- vite --port 4312 --strictPort", cwd: raiz, url: "http://localhost:4312" },
    { command: "npm exec -w apps/voz -- vite --port 4313 --strictPort", cwd: raiz, url: "http://localhost:4313" },
    { command: "npm exec -w apps/ajustes -- vite --port 4314 --strictPort", cwd: raiz, url: "http://localhost:4314", env: { VITE_PONTE: "falsa" } },
    { command: "npm exec -w apps/nuvem -- vite --port 4315 --strictPort", cwd: raiz, url: "http://localhost:4315", env: { VITE_PONTE: "falsa" } },
  ],
});
