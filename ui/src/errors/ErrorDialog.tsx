import { useEffect, useId, useRef } from "react";
import { useTranslation } from "react-i18next";
import { isLanguage } from "../i18n/language";
import { translateMessage } from "../i18n/message";
import { dismissError, useCurrentError, useLogDir } from "./store";

/** Shows one error at a time in plain language; the app keeps running behind it. */
export function ErrorDialog() {
  const { t, i18n } = useTranslation();
  const lang = isLanguage(i18n.language) ? i18n.language : "en";
  const error = useCurrentError();
  const logDir = useLogDir();
  const titleId = useId();
  const okButton = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!error) return;
    okButton.current?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopImmediatePropagation();
        dismissError(error.id);
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [error]);

  if (!error) return null;

  return (
    <div className="error-backdrop">
      <div className="error-dialog" role="alertdialog" aria-modal="true" aria-labelledby={titleId}>
        <h1 id={titleId}>
          <span aria-hidden="true">⚠ </span>
          {t("error.title")}
        </h1>
        <p>{translateMessage(t, lang, error.message)}</p>
        {error.showLogHint && logDir && <p className="error-log">{t("error.logHint", { path: logDir })}</p>}
        <div className="error-actions">
          <button ref={okButton} type="button" onClick={() => dismissError(error.id)}>
            {t("error.ok")}
          </button>
        </div>
      </div>
    </div>
  );
}
