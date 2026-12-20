export const AURA_COLORS = {
  primary: "#7C6CFF",
  secondary: "#2FE0C5",
  background: "#0A0C12",
  surface: "#161A26",
  healthGood: "#3DDC97",
  healthNotice: "#FFB84D",
  errorCritical: "#FF5C6C",
  graphLine: "#7C6CFF",
  graphAreaFill: "rgba(124, 108, 255, 0.20)",
} as const;

export const AURA_TYPOGRAPHY = {
  display: 28,
  title: 20,
  body: 14,
  caption: 12,
  micro: 11,
} as const;

export const AURA_SPACING = [4, 8, 16, 24, 32, 48] as const;

export const ISLAND_DIMENSIONS = {
  collapsed: { width: 196, height: 36 },
  peek: { width: 340, height: 48 },
  expanded: { width: 672, height: 264 }, // 640x208 content + shell padding & tab bar
} as const;
