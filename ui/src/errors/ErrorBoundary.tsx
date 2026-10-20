import { Component, type ErrorInfo, type ReactNode } from "react";
import i18n from "../i18n";
import { logError } from "./log";

interface State {
  failed: boolean;
}

/** If a part of the UI throws while rendering, show a friendly message instead of a blank window. */
export class ErrorBoundary extends Component<{ children: ReactNode }, State> {
  state: State = { failed: false };

  static getDerivedStateFromError(): State {
    return { failed: true };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    logError("UI render error", `${error.message}\n${error.stack ?? ""}\n${info.componentStack ?? ""}`);
  }

  render() {
    if (!this.state.failed) return this.props.children;
    // No hooks in class components: use the i18n instance directly (current language).
    return (
      <div className="error-boundary" role="alert">
        <h1>⚠ {i18n.t("error.ui.title")}</h1>
        <p>{i18n.t("error.ui.body")}</p>
        <button type="button" onClick={() => this.setState({ failed: false })}>
          {i18n.t("error.ui.retry")}
        </button>
      </div>
    );
  }
}
