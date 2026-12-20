import type { IslandTab, ThemeId } from "../types/island";

export interface ToolMeta {
  id: Exclude<IslandTab, "home" | "settings">;
  label: string;
  category: "core" | "utility" | "pro";
  implemented: boolean;
  powerOnly?: boolean;
  summary: string;
}

export const ALL_TOOLS: ToolMeta[] = [
  {
    id: "system",
    label: "System",
    category: "core",
    implemented: true,
    summary: "Health ring, live meters, quick toggles, audio devices & privacy.",
  },
  {
    id: "music",
    label: "Music",
    category: "core",
    implemented: true,
    summary: "Windows media session, album art, timeline & synced lyrics.",
  },
  {
    id: "timer",
    label: "Timer",
    category: "core",
    implemented: true,
    summary: "Focus timers and countdowns.",
  },
  {
    id: "shelf",
    label: "Shelf",
    category: "core",
    implemented: true,
    summary: "Drag-and-drop file path tray.",
  },
  {
    id: "launcher",
    label: "Launcher",
    category: "core",
    implemented: true,
    summary: "Apps, folders, URLs & script tiles.",
  },
  {
    id: "clipboard",
    label: "Clipboard",
    category: "utility",
    implemented: true,
    summary: "Searchable copy history & saved links.",
  },
  {
    id: "notes",
    label: "Notes",
    category: "utility",
    implemented: true,
    summary: "Auto-saving scratchpad & checklists.",
  },
  {
    id: "water",
    label: "Water",
    category: "utility",
    implemented: true,
    summary: "Hydration tracker, instructions & reminder intervals.",
  },
  {
    id: "weather",
    label: "Weather",
    category: "utility",
    implemented: true,
    summary: "Open-Meteo live weather & city switcher (no API key).",
  },
  {
    id: "calendar",
    label: "Calendar",
    category: "utility",
    implemented: false,
    summary: "Local schedule & .ics event reminders (Next batch).",
  },
  {
    id: "links",
    label: "Links",
    category: "utility",
    implemented: true,
    summary: "Saved bookmarks & copied URLs inside Clipboard.",
  },
  {
    id: "messages",
    label: "Messages",
    category: "pro",
    implemented: false,
    summary: "Windows notification feed & quick-reply peek (Next batch).",
  },
  {
    id: "converter",
    label: "Converter",
    category: "utility",
    implemented: false,
    summary: "Image, JSON/YAML/CSV & optional FFmpeg converter (Next batch).",
  },
  {
    id: "screen_time",
    label: "Screen Time",
    category: "pro",
    implemented: true,
    summary: "Foreground app focus & daily usage tracker.",
  },
  {
    id: "analytics",
    label: "Analytics",
    category: "pro",
    implemented: false,
    summary: "Plausible / GA live site metrics via optional API key (Next batch).",
  },
  {
    id: "ai_coding",
    label: "AI Coding",
    category: "pro",
    implemented: true,
    summary: "Local Claude Code / Codex / Antigravity session & token stats.",
  },
  {
    id: "dev",
    label: "Dev",
    category: "pro",
    implemented: false,
    powerOnly: true,
    summary: "Listening ports, localhost tiles, Git & Docker status (Power mode).",
  },
  {
    id: "ask",
    label: "Ask",
    category: "pro",
    implemented: true,
    summary: "Aura Island AI Assistant & Agent (Local + Ollama / API).",
  },
];

export interface ThemeSpec {
  id: ThemeId;
  name: string;
  description: string;
  primary: string;
  secondary: string;
  bg: string;
  surface: string;
  glassRgb: string;
  isLight: boolean;
  previewBg: string;
  previewCard: string;
  previewAccent: string;
  previewSecondary: string;
  gradient?: string;
}

export const THEMES: ThemeSpec[] = [
  {
    id: "pure_black",
    name: "Pure Black",
    description: "Monochrome on true black",
    primary: "#FFFFFF",
    secondary: "#A1A1AA",
    bg: "#000000",
    surface: "#090A0D",
    glassRgb: "5, 6, 8",
    isLight: false,
    previewBg: "#000000",
    previewCard: "#121318",
    previewAccent: "#FFFFFF",
    previewSecondary: "#71717A",
  },
  {
    id: "ember_dark",
    name: "Ember Dark",
    description: "Black with an orange accent",
    primary: "#FF6B3D",
    secondary: "#FFB84D",
    bg: "#0C0908",
    surface: "#18110E",
    glassRgb: "24, 17, 14",
    isLight: false,
    previewBg: "#0E0907",
    previewCard: "#1D1410",
    previewAccent: "#FF6B3D",
    previewSecondary: "#FFB84D",
  },
  {
    id: "vivid",
    name: "Vivid",
    description: "Black with a blue accent",
    primary: "#3B82F6",
    secondary: "#38BDF8",
    bg: "#060912",
    surface: "#0D1526",
    glassRgb: "13, 21, 38",
    isLight: false,
    previewBg: "#070B16",
    previewCard: "#111D35",
    previewAccent: "#3B82F6",
    previewSecondary: "#38BDF8",
  },
  {
    id: "silver",
    name: "Silver",
    description: "Light panel; the notch stays black",
    primary: "#2563EB",
    secondary: "#0D9488",
    bg: "#EEF2F7",
    surface: "#FFFFFF",
    glassRgb: "244, 247, 252",
    isLight: true,
    previewBg: "#E6EBF2",
    previewCard: "#FFFFFF",
    previewAccent: "#1F2937",
    previewSecondary: "#2563EB",
  },
  {
    id: "modern",
    name: "Modern",
    description: "Near black, colour icons, ivory hero",
    primary: "#F4EFE6",
    secondary: "#FF7A59",
    bg: "#0B0C10",
    surface: "#14161D",
    glassRgb: "20, 22, 29",
    isLight: false,
    previewBg: "#0B0C10",
    previewCard: "#181B24",
    previewAccent: "#F4EFE6",
    previewSecondary: "#FF7A59",
  },
  {
    id: "bento",
    name: "Bento",
    description: "Cream with bold colour blocks",
    primary: "#18181B",
    secondary: "#FB7185",
    bg: "#F6EFE4",
    surface: "#FFFBF4",
    glassRgb: "248, 241, 229",
    isLight: true,
    previewBg: "#F6EFE4",
    previewCard: "#FDE68A",
    previewAccent: "#FB7185",
    previewSecondary: "#93C5FD",
  },
  {
    id: "liquid_glass",
    name: "Liquid Glass (Beta)",
    description: "Refractive frosted glass with specular rim",
    primary: "#8B5CF6",
    secondary: "#22D3EE",
    bg: "#0B1024",
    surface: "#151D3B",
    glassRgb: "38, 48, 96",
    isLight: false,
    previewBg: "linear-gradient(135deg, #2563EB 0%, #7C3AED 55%, #C026D3 100%)",
    previewCard: "rgba(255, 255, 255, 0.22)",
    previewAccent: "#FFFFFF",
    previewSecondary: "#22D3EE",
    gradient:
      "linear-gradient(135deg, rgba(72, 98, 245, 0.36) 0%, rgba(168, 85, 247, 0.24) 52%, rgba(34, 211, 238, 0.22) 100%)",
  },
];

export function applyThemeToDocument(themeId: ThemeId, opacityPct: number) {
  if (typeof document === "undefined") return;
  const spec = THEMES.find((t) => t.id === themeId) ?? THEMES[6];
  const root = document.documentElement;
  root.dataset.theme = spec.id;
  const alpha = Math.min(1, Math.max(0.45, opacityPct / 100));

  root.style.setProperty("--aura-primary", spec.primary);
  root.style.setProperty("--aura-secondary", spec.secondary);
  root.style.setProperty("--aura-bg", spec.bg);
  root.style.setProperty("--aura-surface", spec.surface);
  root.style.setProperty(
    "--aura-surface-glass",
    spec.gradient ?? `rgba(${spec.glassRgb}, ${alpha.toFixed(2)})`,
  );
  root.style.setProperty("--aura-graph-line", spec.primary);

  if (spec.isLight) {
    root.style.setProperty("--aura-text-primary", "#111827");
    root.style.setProperty("--aura-text-secondary", "#374151");
    root.style.setProperty("--aura-text-muted", "#6B7280");
    root.style.setProperty("--aura-border", "rgba(17, 24, 39, 0.14)");
    root.style.setProperty("--aura-border-strong", "rgba(17, 24, 39, 0.24)");
    root.style.setProperty("--aura-card-bg", "rgba(255, 255, 255, 0.68)");
  } else if (spec.id === "liquid_glass") {
    root.style.setProperty("--aura-text-primary", "#F8FAFC");
    root.style.setProperty("--aura-text-secondary", "rgba(241, 245, 249, 0.82)");
    root.style.setProperty("--aura-text-muted", "rgba(226, 232, 240, 0.62)");
    root.style.setProperty("--aura-border", "rgba(255, 255, 255, 0.28)");
    root.style.setProperty("--aura-border-strong", "rgba(255, 255, 255, 0.45)");
    root.style.setProperty("--aura-card-bg", "rgba(255, 255, 255, 0.11)");
  } else {
    root.style.setProperty("--aura-text-primary", "#F3F5FA");
    root.style.setProperty("--aura-text-secondary", "#A6B0C3");
    root.style.setProperty("--aura-text-muted", "#707A8E");
    root.style.setProperty("--aura-border", "rgba(255, 255, 255, 0.10)");
    root.style.setProperty("--aura-border-strong", "rgba(255, 255, 255, 0.20)");
    root.style.setProperty("--aura-card-bg", "rgba(10, 12, 18, 0.44)");
  }
}
