const APP_COLOR_MAP: Array<[string, string]> = [
  ["spotify", "29, 185, 84"],
  ["youtube", "239, 68, 68"],
  ["chrome", "239, 68, 68"],
  ["brave", "251, 84, 43"],
  ["msedge", "14, 165, 233"],
  ["edge", "14, 165, 233"],
  ["vlc", "255, 149, 0"],
  ["apple", "250, 45, 72"],
  ["music", "250, 45, 72"],
  ["tidal", "0, 255, 255"],
  ["soundcloud", "255, 85, 0"],
  ["firefox", "255, 113, 57"],
];

const DEFAULT_AMBIENT_RGB = "124, 108, 255";

export function fallbackAppRgb(sourceApp?: string | null): string {
  const key = (sourceApp ?? "").toLowerCase();
  if (!key) {
    return DEFAULT_AMBIENT_RGB;
  }
  for (const [needle, rgb] of APP_COLOR_MAP) {
    if (key.includes(needle)) {
      return rgb;
    }
  }
  return DEFAULT_AMBIENT_RGB;
}

function boostVibrance(r: number, g: number, b: number): string {
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  if (max < 48) {
    return DEFAULT_AMBIENT_RGB;
  }
  const avg = (r + g + b) / 3;
  const boost = max - min > 14 ? 1.28 : 1.08;
  const nr = Math.min(255, Math.max(24, Math.round(avg + (r - avg) * boost)));
  const ng = Math.min(255, Math.max(24, Math.round(avg + (g - avg) * boost)));
  const nb = Math.min(255, Math.max(24, Math.round(avg + (b - avg) * boost)));
  return `${nr}, ${ng}, ${nb}`;
}

export async function extractDominantRgb(
  thumbnailDataUrl: string | null | undefined,
  sourceApp?: string | null,
): Promise<string> {
  const fallback = fallbackAppRgb(sourceApp);
  if (!thumbnailDataUrl) {
    return fallback;
  }

  return new Promise((resolve) => {
    const img = new Image();
    img.onload = () => {
      try {
        const size = 16;
        const canvas = document.createElement("canvas");
        canvas.width = size;
        canvas.height = size;
        const ctx = canvas.getContext("2d", { willReadFrequently: true });
        if (!ctx) {
          resolve(fallback);
          return;
        }
        ctx.drawImage(img, 0, 0, size, size);
        const { data } = ctx.getImageData(0, 0, size, size);

        let vividR = 0;
        let vividG = 0;
        let vividB = 0;
        let vividWeight = 0;

        let allR = 0;
        let allG = 0;
        let allB = 0;
        let allCount = 0;

        for (let i = 0; i < data.length; i += 4) {
          const alpha = data[i + 3];
          if (alpha < 120) continue;

          const r = data[i];
          const g = data[i + 1];
          const b = data[i + 2];
          const brightness = (r + g + b) / 3;
          if (brightness < 24 || brightness > 240) continue;

          allR += r;
          allG += g;
          allB += b;
          allCount += 1;

          const chroma = Math.max(r, g, b) - Math.min(r, g, b);
          if (chroma >= 26) {
            const weight = chroma / 255;
            vividR += r * weight;
            vividG += g * weight;
            vividB += b * weight;
            vividWeight += weight;
          }
        }

        if (vividWeight > 0) {
          resolve(
            boostVibrance(
              vividR / vividWeight,
              vividG / vividWeight,
              vividB / vividWeight,
            ),
          );
          return;
        }

        if (allCount > 0) {
          resolve(
            boostVibrance(allR / allCount, allG / allCount, allB / allCount),
          );
          return;
        }
      } catch {
        // Ignore tainted or unreadable canvas data and fall back to app color.
      }
      resolve(fallback);
    };
    img.onerror = () => resolve(fallback);
    img.src = thumbnailDataUrl;
  });
}
