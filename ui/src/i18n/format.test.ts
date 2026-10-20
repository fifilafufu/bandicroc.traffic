import i18next from "i18next";
import { describe, expect, it } from "vitest";
import { formatDate, formatNumber, formatPercent } from "./format";
import { detectInitialLanguage } from "./language";
import { translateMessage } from "./message";

// Intl uses a non-breaking space as the Polish thousands separator.
const plain = (s: string) => s.replace(/[  ]/g, " ");

describe("number and date formatting", () => {
  it("formats numbers per language", () => {
    expect(plain(formatNumber(12345.6, "pl", 1))).toBe("12 345,6");
    expect(formatNumber(12345.6, "en", 1)).toBe("12,345.6");
    expect(formatNumber(0.5, "pl")).toBe("0,5");
    expect(formatNumber(0.5, "en")).toBe("0.5");
  });

  it("formats percentages per language", () => {
    expect(plain(formatPercent(0.456, "pl"))).toBe("46%");
    expect(formatPercent(1, "en")).toBe("100%");
  });

  it("formats dates per language", () => {
    const date = new Date(2026, 9, 20);
    expect(formatDate(date, "pl")).toBe("20 października 2026");
    expect(formatDate(date, "en")).toBe("20 October 2026");
  });
});

describe("initial language", () => {
  it("prefers the saved choice, then the system language, then English", () => {
    expect(detectInitialLanguage("en", ["pl-PL"])).toBe("en");
    expect(detectInitialLanguage(null, ["pl-PL", "en-US"])).toBe("pl");
    expect(detectInitialLanguage("xx", ["de-DE", "en-GB"])).toBe("en");
    expect(detectInitialLanguage(null, ["de-DE"])).toBe("en");
  });
});

describe("messages from the core", () => {
  it("translates keys and formats parameters for the current language", async () => {
    const i18n = i18next.createInstance();
    await i18n.init({
      lng: "pl",
      resources: {
        pl: { translation: { flow: "{{road}}: {{value}} E/h", roadClass: { GP: "droga główna ruchu przyspieszonego" } } },
      },
      interpolation: { escapeValue: false },
    });
    const text = translateMessage(i18n.t, "pl", {
      key: "flow",
      params: { road: { type: "key", value: "roadClass.GP" }, value: { type: "num", value: 1234.5 } },
    });
    expect(plain(text)).toBe("droga główna ruchu przyspieszonego: 1234,5 E/h");
  });
});
