import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// https://vitejs.dev/config/
export default defineConfig({
  // Relative asset paths so the built app also loads from file:// (Electron).
  base: "./",
  plugins: [react()],
});
