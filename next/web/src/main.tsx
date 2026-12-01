import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./documents/documents";
import { App } from "./App";
import "./index.css";
import "./editor/language";

const root = document.getElementById("root");
if (!root) throw new Error("index.html has no #root element");

createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
