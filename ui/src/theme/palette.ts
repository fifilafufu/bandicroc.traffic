// Fixed interface colours for both themes (not user-customisable). Data colours that users
// can change (congestion, and later road classes, zones and particles) live in presets.ts.

export const THEMES = ["light", "dark"] as const;
export type Theme = (typeof THEMES)[number];

export interface UiPalette {
  bg: string;
  surface: string;
  border: string;
  text: string;
  textMuted: string;
  accent: string;
}

export const UI_PALETTES: Record<Theme, UiPalette> = {
  light: {
    bg: "#F6F4EF",
    surface: "#FDFCFA",
    border: "#E4E0D8",
    text: "#3F3C36",
    textMuted: "#6E6A62",
    accent: "#5F7690",
  },
  dark: {
    bg: "#1C1D20",
    surface: "#25272B",
    border: "#383A3F",
    text: "#E6E3DC",
    textMuted: "#A6A29A",
    accent: "#8FA3BA",
  },
};
