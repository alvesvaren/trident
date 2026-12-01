import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

export default defineConfig({
  plugins: [tailwindcss(), react({ babel: { plugins: [["babel-plugin-react-compiler"]] } })],
  worker: { format: "es" },
  server: { port: 5174, strictPort: true },
  preview: { port: 4173, strictPort: true },
});
