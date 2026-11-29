import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react(), tailwindcss()],
  clearScreen: false,
  // The window's content security policy only loads files of the app itself, never data: URIs.
  build: { assetsInlineLimit: 0 },
});
