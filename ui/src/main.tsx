import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./theme"; // applies the saved theme before the first render (no light flash in dark mode)
import "./i18n";
import { App } from "./App";
import "./styles.css";

const rootElement = document.getElementById("root");
if (rootElement) {
  createRoot(rootElement).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}
