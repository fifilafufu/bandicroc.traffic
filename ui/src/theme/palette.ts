// Colour tokens for both themes. The values become CSS custom properties (--bg, --los-a, ...)
// so the stylesheet and, later, the map layers read the same palette.
//
// LOS colours: lightness changes steadily from A to F (darker in light mode, brighter in dark
// mode), with hue going blue → teal → olive → brown/orange → red → violet/pink. palette.test.ts
// checks contrast against the background and that every pair stays distinguishable under
// simulated protanopia, deuteranopia and tritanopia.

export const LOS_LEVELS = ["A", "B", "C", "D", "E", "F"] as const;
export type LosLevel = (typeof LOS_LEVELS)[number];

export interface ThemePalette {
  bg: string;
  surface: string;
  border: string;
  text: string;
  textMuted: string;
  accent: string;
  /** LOS A…F, in that order. */
  los: readonly [string, string, string, string, string, string];
}

export const PALETTES: Record<"light" | "dark", ThemePalette> = {
  light: {
    bg: "#F6F4EF",
    surface: "#FDFCFA",
    border: "#E4E0D8",
    text: "#3F3C36",
    textMuted: "#6E6A62",
    accent: "#5F7690",
    los: ["#1294D0", "#078487", "#766803", "#783601", "#740113", "#261869"],
  },
  dark: {
    bg: "#1C1D20",
    surface: "#25272B",
    border: "#383A3F",
    text: "#E6E3DC",
    textMuted: "#A6A29A",
    accent: "#8FA3BA",
    los: ["#0B77A8", "#039599", "#B29E16", "#FC9C4E", "#FFB4A7", "#FFD0E8"],
  },
};
