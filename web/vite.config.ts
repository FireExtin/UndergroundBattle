// Purpose: Configures Vite and Vitest for the React + TypeScript web workspace.
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  // Keep React cacheable across board updates. Three.js still loads on demand.
  build: {
    rolldownOptions: { output: { codeSplitting: {
      groups: [{ name: 'react', test: /node_modules[\\/](react|react-dom|scheduler)[\\/]/ }],
    } } },
  },
  server: {
    proxy: {
      "/api": "http://127.0.0.1:8091"
    }
  },
  test: {
    environment: "jsdom",
    setupFiles: ["src/test/setup.ts"],
    testTimeout: 20000,
    include: ["src/**/*.test.ts", "src/**/*.test.tsx", "src/**/*.test.jsx"]
  }
});
