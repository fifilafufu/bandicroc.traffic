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
  /** Something that cannot be built or is broken (the red drawing preview and its reason). */
  problem: string;
}

export const UI_PALETTES: Record<Theme, UiPalette> = {
  light: {
    bg: "#F7F3EA",
    surface: "#FDFBF6",
    border: "#E5DED0",
    text: "#3F3C36",
    textMuted: "#6E6A62",
    accent: "#5F7690",
    problem: "#B04434",
  },
  dark: {
    bg: "#1F1E1B",
    surface: "#282724",
    border: "#3B3935",
    text: "#E6E3DC",
    textMuted: "#A6A29A",
    accent: "#8FA3BA",
    problem: "#E58272",
  },
};
