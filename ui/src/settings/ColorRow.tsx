import { useEffect, useId, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { normalizeHex } from "../theme/colorSettings";

interface ColorRowProps {
  /** Visible name of the colour, e.g. "LOS A". */
  name: string;
  /** Preview shown before the name (e.g. a line in the colour). */
  preview: ReactNode;
  value: string;
  isCustom: boolean;
  onChange: (hex: string) => void;
  onReset: () => void;
}

/** One customisable colour: preview, name, native colour picker, hex field and reset. */
export function ColorRow({ name, preview, value, isCustom, onChange, onReset }: ColorRowProps) {
  const { t } = useTranslation();
  const [text, setText] = useState(value);
  const [invalid, setInvalid] = useState(false);
  const errorId = useId();

  useEffect(() => {
    setText(value);
    setInvalid(false);
  }, [value]);

  const commitText = () => {
    const hex = normalizeHex(text);
    if (hex) {
      setInvalid(false);
      if (hex !== value) onChange(hex);
    } else {
      setInvalid(true);
    }
  };

  return (
    <div className="color-row">
      {preview}
      <span className="color-row-name">
        {name}
        {isCustom && <span className="color-row-custom">{t("settings.colors.custom")}</span>}
      </span>
      <input
        type="color"
        className="color-row-picker"
        value={value.toLowerCase()}
        aria-label={t("settings.colors.pickerLabel", { name })}
        onChange={(e) => onChange(e.target.value.toUpperCase())}
      />
      <input
        type="text"
        className={invalid ? "color-row-hex invalid" : "color-row-hex"}
        value={text}
        spellCheck={false}
        maxLength={7}
        aria-label={t("settings.colors.hexLabel", { name })}
        aria-invalid={invalid}
        aria-describedby={invalid ? errorId : undefined}
        onChange={(e) => setText(e.target.value)}
        onBlur={commitText}
        onKeyDown={(e) => e.key === "Enter" && commitText()}
      />
      <button
        type="button"
        className="color-row-reset"
        disabled={!isCustom}
        aria-label={t("settings.colors.resetAria", { name })}
        onClick={onReset}
      >
        {t("settings.colors.reset")}
      </button>
      {invalid && (
        <span id={errorId} className="color-row-error" role="alert">
          {t("settings.colors.invalidHex")}
        </span>
      )}
    </div>
  );
}
