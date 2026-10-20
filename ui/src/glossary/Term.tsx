import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { isLanguage } from "../i18n/language";
import { getTerm, openGlossary } from ".";

const SHOW_DELAY_MS = 250;
const TOOLTIP_WIDTH_PX = 300;
const MARGIN_PX = 8;

interface TermProps {
  /** Glossary term id from data/glossary/terms.json. */
  id: string;
  /** Visible text; defaults to the term's abbreviation or name in the current language. */
  children?: ReactNode;
}

/** A glossary-linked term: underlined, a definition tooltip on hover or keyboard focus, and
 *  click (or Enter) opens the full glossary entry. */
export function Term({ id, children }: TermProps) {
  const { i18n } = useTranslation();
  const lang = isLanguage(i18n.language) ? i18n.language : "en";
  const term = getTerm(id);
  const tooltipId = useId();
  const anchor = useRef<HTMLSpanElement>(null);
  const timer = useRef<number | undefined>(undefined);
  const [position, setPosition] = useState<{ left: number; top: number; above: boolean } | null>(null);

  useEffect(() => () => window.clearTimeout(timer.current), []);

  if (!term) {
    // Unknown id: show the text without a tooltip; the glossary test reports the missing id.
    return <>{children}</>;
  }

  const show = () => {
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      const rect = anchor.current?.getBoundingClientRect();
      if (!rect) return;
      const left = Math.min(
        Math.max(MARGIN_PX, rect.left),
        window.innerWidth - TOOLTIP_WIDTH_PX - MARGIN_PX,
      );
      const above = rect.bottom > window.innerHeight * 0.6;
      setPosition({ left, top: above ? rect.top - MARGIN_PX : rect.bottom + MARGIN_PX, above });
    }, SHOW_DELAY_MS);
  };
  const hide = () => {
    window.clearTimeout(timer.current);
    setPosition(null);
  };

  const name = term.term[lang];
  const abbr = term.abbr?.[lang];

  return (
    <span
      ref={anchor}
      className="term"
      role="button"
      tabIndex={0}
      aria-describedby={position ? tooltipId : undefined}
      onMouseEnter={show}
      onMouseLeave={hide}
      onFocus={show}
      onBlur={hide}
      onKeyDown={(e) => {
        if (e.key === "Escape") hide();
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          hide();
          openGlossary(id);
        }
      }}
      onClick={() => {
        hide();
        openGlossary(id);
      }}
    >
      {children ?? abbr ?? name}
      {position && (
        <span
          id={tooltipId}
          role="tooltip"
          className={position.above ? "term-tooltip above" : "term-tooltip"}
          style={{ left: position.left, top: position.top, width: TOOLTIP_WIDTH_PX }}
        >
          <span className="term-tooltip-name">
            {name}
            {abbr && abbr !== name && <span className="term-tooltip-abbr">{abbr}</span>}
          </span>
          <span className="term-tooltip-short">{term.short[lang]}</span>
          {term.formula && <code className="term-tooltip-formula">{term.formula[lang]}</code>}
        </span>
      )}
    </span>
  );
}
