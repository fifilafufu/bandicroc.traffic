import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { installGlobalErrorLogging } from "./errors/log";
import "./theme"; // applies the saved theme before the first render (no light flash in dark mode)
import "./i18n";
import { App } from "./App";
import { ErrorBoundary } from "./errors/ErrorBoundary";
import "./styles.css";

installGlobalErrorLogging();

const rootElement = document.getElementById("root");
if (rootElement) {
  createRoot(rootElement).render(
    <StrictMode>
      <ErrorBoundary>
        <App />
      </ErrorBoundary>
    </StrictMode>,
  );
}
