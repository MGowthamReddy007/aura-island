import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { motion } from "framer-motion";
import type {
  AudioPeakSnapshot,
  BatteryInfo,
  NotchAnimation,
  NotchStyle,
} from "../types/island";

interface NotchPillProps {
  mode: "collapsed" | "peek";
  notchStyle: NotchStyle;
  notchAnim: NotchAnimation;
  reduceMotion: boolean;
  isMusicPlaying: boolean;
  ambientRgb: string | null;
  musicLabel: string;
  timerLabel: string | null;
  waterDueLabel: string | null;
  notice: string | null;
  battery: BatteryInfo | null;
  onExpand: () => void;
  onMouseEnter: () => void;
  onMouseLeave: () => void;
}

const isTauriRuntime = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

function useLiveAudioBeat(active: boolean, reduceMotion: boolean) {
  const [levels, setLevels] = useState<[number, number, number, number, number, number]>([
    0.2, 0.4, 0.3, 0.5, 0.35, 0.2,
  ]);
  const [energy, setEnergy] = useState(0);
  const smoothedRef = useRef(0);
  const phaseRef = useRef(0);

  useEffect(() => {
    if (!active || reduceMotion) {
      smoothedRef.current = 0;
      setEnergy(0);
      return;
    }

    let cancelled = false;
    let timerId: number | null = null;

    const tick = async () => {
      phaseRef.current += 0.42;
      const p = phaseRef.current;

      let rawPeak = 0;
      let rawL = 0;
      let rawR = 0;
      if (isTauriRuntime()) {
        try {
          const snap = await invoke<AudioPeakSnapshot>("get_audio_peak");
          rawPeak = snap.peak;
          rawL = snap.left;
          rawR = snap.right;
        } catch {
          rawPeak = 0;
        }
      }

      if (cancelled) return;

      // Boost quiet real peaks gently so typical laptop volume looks vivid & punchy
      const livePeak = rawPeak > 0.008 ? Math.min(1, Math.pow(rawPeak, 0.62) * 1.18) : 0;
      const liveL = rawL > 0.008 ? Math.min(1, Math.pow(rawL, 0.62) * 1.18) : livePeak;
      const liveR = rawR > 0.008 ? Math.min(1, Math.pow(rawR, 0.62) * 1.18) : livePeak;

      // Fallback soft beat motion if browser/endpoint reports zero while playing
      const fallback = 0.28 + 0.24 * Math.abs(Math.sin(p)) + 0.14 * Math.abs(Math.sin(p * 2.1));
      const target = livePeak > 0.01 ? livePeak : fallback;

      // Snappy attack, smooth release
      const prev = smoothedRef.current;
      const alpha = target > prev ? 0.62 : 0.28;
      const nextEnergy = prev + (target - prev) * alpha;
      smoothedRef.current = nextEnergy;

      const baseL = livePeak > 0.01 ? liveL : target;
      const baseR = livePeak > 0.01 ? liveR : target;

      setEnergy(nextEnergy);
      setLevels([
        Math.min(1, Math.max(0.16, baseL * (0.55 + 0.45 * Math.abs(Math.sin(p * 1.1))))),
        Math.min(1, Math.max(0.22, baseL * (0.72 + 0.35 * Math.abs(Math.sin(p * 1.7 + 0.8))))),
        Math.min(1, Math.max(0.28, nextEnergy * (0.85 + 0.25 * Math.abs(Math.sin(p * 2.2 + 1.6))))),
        Math.min(1, Math.max(0.26, nextEnergy * (0.82 + 0.28 * Math.abs(Math.sin(p * 1.9 + 2.4))))),
        Math.min(1, Math.max(0.22, baseR * (0.70 + 0.36 * Math.abs(Math.sin(p * 1.5 + 3.2))))),
        Math.min(1, Math.max(0.16, baseR * (0.52 + 0.46 * Math.abs(Math.sin(p * 1.2 + 4.1))))),
      ]);

      timerId = window.setTimeout(() => {
        void tick();
      }, 60);
    };

    void tick();
    return () => {
      cancelled = true;
      if (timerId !== null) window.clearTimeout(timerId);
    };
  }, [active, reduceMotion]);

  return { levels, energy };
}

function BatteryIndicator({ battery }: { battery: BatteryInfo | null }) {
  if (!battery || !battery.available) {
    return null;
  }
  const pct = Math.min(100, Math.max(0, battery.percent));
  const fillWidth = Math.max(1.5, (pct / 100) * 14);
  const fillColor =
    battery.charging ? "#3DDC97" : pct <= 20 ? "#FF5C6C" : "#FFFFFF";

  return (
    <span className="notch-battery aura-tabular" title={battery.charging ? "Charging" : "Battery"}>
      <svg
        width="20"
        height="11"
        viewBox="0 0 22 12"
        className="notch-battery-svg"
        aria-hidden="true"
      >
        <rect
          x="1"
          y="1"
          width="17"
          height="10"
          rx="2.6"
          fill="rgba(255,255,255,0.18)"
          stroke="rgba(255,255,255,0.45)"
          strokeWidth="1"
        />
        <rect
          x="2.5"
          y="2.5"
          width={fillWidth}
          height="7"
          rx="1.5"
          fill={fillColor}
        />
        <rect
          x="19.2"
          y="4"
          width="1.8"
          height="4"
          rx="0.9"
          fill="rgba(255,255,255,0.65)"
        />
      </svg>
      <span className="notch-battery-pct">{pct}</span>
    </span>
  );
}

function NotchMarqueeText({
  text,
  reduceMotion,
  className = "notch-text-truncate",
  minScrollLen = 12,
}: {
  text: string;
  reduceMotion: boolean;
  className?: string;
  minScrollLen?: number;
}) {
  const shouldScroll = !reduceMotion && text.length > minScrollLen;
  if (!shouldScroll) {
    return <span className={className}>{text}</span>;
  }

  const durationSec = Math.max(6.5, Math.min(18, text.length * 0.34));
  return (
    <span className="notch-marquee-viewport" title={text}>
      <span
        className="notch-marquee-track"
        style={{ animationDuration: `${durationSec}s` }}
      >
        <span className="notch-marquee-item">{text}</span>
        <span className="notch-marquee-item" aria-hidden="true">
          {text}
        </span>
      </span>
    </span>
  );
}

function LiveBeatBars({
  levels,
  ambientRgb,
}: {
  levels: [number, number, number, number, number, number];
  ambientRgb: string | null;
}) {
  const accent = ambientRgb ?? "47, 224, 197";
  return (
    <span className="notch-beat-bars notch-beat-bars--live" aria-hidden="true">
      {levels.map((lvl, idx) => (
        <span
          key={idx}
          style={{
            height: `${Math.round(3 + lvl * 13)}px`,
            background: `linear-gradient(180deg, #FFFFFF 0%, rgb(${accent}) 65%, rgba(${accent}, 0.55) 100%)`,
            boxShadow: lvl > 0.45 ? `0 0 ${Math.round(lvl * 8)}px rgba(${accent}, 0.85)` : "none",
          }}
        />
      ))}
    </span>
  );
}

/**
 * Concave MacBook-style notch path with inverse-radius top ears and rounded bottom corners.
 */
function ConcaveNotchBackdrop({
  width,
  height,
  stroke,
  ambientRgb,
  beatEnergy,
  glow,
  comet,
}: {
  width: number;
  height: number;
  stroke: string;
  ambientRgb?: string | null;
  beatEnergy: number;
  glow?: boolean;
  comet?: boolean;
}) {
  const ear = 13;
  const r = 12;
  const leftX = ear;
  const rightX = width - ear;
  const bottomY = height - 1;

  const d = [
    `M 0 0`,
    `Q ${leftX - 2} 0 ${leftX} ${ear}`,
    `L ${leftX} ${bottomY - r}`,
    `Q ${leftX} ${bottomY} ${leftX + r} ${bottomY}`,
    `L ${rightX - r} ${bottomY}`,
    `Q ${rightX} ${bottomY} ${rightX} ${bottomY - r}`,
    `L ${rightX} ${ear}`,
    `Q ${rightX + 2} 0 ${width} 0`,
    `Z`,
  ].join(" ");

  const borderPath = [
    `M 0 0.5`,
    `Q ${leftX - 2} 0.5 ${leftX} ${ear}`,
    `L ${leftX} ${bottomY - r}`,
    `Q ${leftX} ${bottomY} ${leftX + r} ${bottomY}`,
    `L ${rightX - r} ${bottomY}`,
    `Q ${rightX} ${bottomY} ${rightX} ${bottomY - r}`,
    `L ${rightX} ${ear}`,
    `Q ${rightX + 2} 0.5 ${width} 0.5`,
  ].join(" ");

  const accent = ambientRgb ?? "47, 224, 197";
  const glowPx = Math.round(4 + beatEnergy * 14);
  const fillAlphaTop = ambientRgb ? Math.min(0.62, 0.28 + beatEnergy * 0.34).toFixed(2) : "0";
  const fillAlphaBot = ambientRgb ? Math.min(0.45, 0.16 + beatEnergy * 0.26).toFixed(2) : "0";

  return (
    <svg
      viewBox={`0 0 ${width} ${height}`}
      className={`notch-svg-bg ${glow ? "notch-svg-bg--glow" : ""}`}
      style={
        ambientRgb && beatEnergy > 0
          ? {
              filter: `drop-shadow(0 ${Math.round(1 + beatEnergy * 3)}px ${glowPx}px rgba(${accent}, ${(0.35 + beatEnergy * 0.55).toFixed(2)}))`,
            }
          : undefined
      }
      preserveAspectRatio="none"
      aria-hidden="true"
    >
      <defs>
        {comet && (
          <linearGradient id="auraCometGrad" x1="0%" y1="0%" x2="100%" y2="0%">
            <stop offset="0%" stopColor="rgba(255,255,255,0.12)" />
            <stop offset="45%" stopColor="#8B5CF6" />
            <stop offset="55%" stopColor="#22D3EE" />
            <stop offset="100%" stopColor="rgba(255,255,255,0.12)" />
          </linearGradient>
        )}
        {ambientRgb && (
          <linearGradient id="auraAmbientFill" x1="0%" y1="0%" x2="100%" y2="100%">
            <stop offset="0%" stopColor={`rgba(${ambientRgb}, ${fillAlphaTop})`} />
            <stop offset="52%" stopColor="#07090F" />
            <stop offset="100%" stopColor={`rgba(${ambientRgb}, ${fillAlphaBot})`} />
          </linearGradient>
        )}
      </defs>
      <path d={d} fill={ambientRgb ? "url(#auraAmbientFill)" : "#050608"} />
      <path
        d={borderPath}
        fill="none"
        stroke={comet ? "url(#auraCometGrad)" : stroke}
        strokeWidth={beatEnergy > 0.05 ? (1.5 + beatEnergy * 1.1).toFixed(2) : comet || glow || ambientRgb ? "1.6" : "1.1"}
      />
    </svg>
  );
}

export function NotchPill({
  mode,
  notchStyle,
  notchAnim,
  reduceMotion,
  isMusicPlaying,
  ambientRgb,
  musicLabel,
  timerLabel,
  waterDueLabel,
  notice,
  battery,
  onExpand,
  onMouseEnter,
  onMouseLeave,
}: NotchPillProps) {
  const [now, setNow] = useState(() => new Date());
  const { levels, energy } = useLiveAudioBeat(isMusicPlaying, reduceMotion);

  useEffect(() => {
    const id = window.setInterval(() => setNow(new Date()), 10_000);
    return () => window.clearInterval(id);
  }, []);

  const time24 = now.toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  });

  const isPill = notchStyle === "pill_island";
  const isMinimal = notchStyle === "minimal_bar";
  const isGlow = notchStyle === "glow_notch" || isMusicPlaying;
  const isComet =
    notchStyle === "comet_notch" || (!reduceMotion && notchAnim === "comet");
  const isEyes = notchStyle === "eyes_notch";

  const width = mode === "peek" ? 356 : 236;
  const height = mode === "peek" ? 46 : isMinimal ? 26 : 36;

  const accent = ambientRgb ?? "47, 224, 197";
  const strokeColor =
    isMusicPlaying
      ? `rgba(${accent}, ${(0.58 + energy * 0.42).toFixed(2)})`
      : isGlow
        ? "rgba(139, 92, 246, 0.65)"
        : "rgba(116, 78, 76, 0.55)";

  const beatScaleX = isMusicPlaying && !reduceMotion ? 1 + energy * 0.032 : 1;
  const beatScaleY = isMusicPlaying && !reduceMotion ? 1 + energy * 0.055 : 1;

  const springTransition = reduceMotion
    ? { duration: 0.01 }
    : { type: "spring" as const, stiffness: 420, damping: 34, mass: 0.7 };

  const leftContent = () => {
    if (mode === "peek" && notice) {
      return (
        <NotchMarqueeText
          text={notice}
          reduceMotion={reduceMotion}
          minScrollLen={16}
        />
      );
    }
    if (isMusicPlaying) {
      return (
        <span className="notch-music-left">
          <LiveBeatBars levels={levels} ambientRgb={ambientRgb} />
          <NotchMarqueeText
            text={musicLabel}
            reduceMotion={reduceMotion}
            minScrollLen={9}
          />
        </span>
      );
    }
    if (timerLabel) {
      return (
        <NotchMarqueeText
          text={timerLabel}
          reduceMotion={reduceMotion}
          className="notch-accent-text aura-tabular"
          minScrollLen={14}
        />
      );
    }
    if (waterDueLabel) {
      return <span className="notch-accent-text">{waterDueLabel}</span>;
    }
    return <span className="notch-time aura-tabular">{time24}</span>;
  };

  if (isPill) {
    return (
      <div className="island-viewport">
        <motion.button
          type="button"
          className={[
            "island-shell",
            mode === "peek" ? "island-shell--peek" : "island-shell--collapsed",
            !reduceMotion && notchAnim === "breathe" && !isMusicPlaying
              ? "notch-anim--breathe"
              : "",
            isComet ? "notch-anim--comet" : "",
          ]
            .filter(Boolean)
            .join(" ")}
          style={
            isMusicPlaying
              ? {
                  transform: `scale(${beatScaleX.toFixed(4)}, ${beatScaleY.toFixed(4)})`,
                  background: `linear-gradient(135deg, rgba(${accent}, ${(0.28 + energy * 0.34).toFixed(2)}), rgba(10, 14, 22, 0.88))`,
                  borderColor: `rgba(${accent}, ${(0.55 + energy * 0.45).toFixed(2)})`,
                  boxShadow: `inset 0 1px 0 rgba(255,255,255,0.34), 0 0 ${Math.round(8 + energy * 18)}px rgba(${accent}, ${(0.28 + energy * 0.45).toFixed(2)})`,
                }
              : undefined
          }
          onClick={onExpand}
          onMouseEnter={onMouseEnter}
          onMouseLeave={onMouseLeave}
          aria-label="Expand Aura Island"
          transition={springTransition}
          layout={!reduceMotion}
        >
          {leftContent()}
          {isEyes && !isMusicPlaying && (
            <span className="notch-eyes" aria-hidden="true">
              <span className="notch-eye" />
              <span className="notch-eye" />
            </span>
          )}
          <BatteryIndicator battery={battery} />
        </motion.button>
      </div>
    );
  }

  return (
    <div className="island-viewport island-viewport--flush">
      <motion.button
        type="button"
        className={[
          "notch-flush-btn",
          isMinimal ? "notch-flush-btn--minimal" : "",
          !reduceMotion && notchAnim === "breathe" && !isMusicPlaying
            ? "notch-anim--breathe"
            : "",
        ]
          .filter(Boolean)
          .join(" ")}
        style={{
          width,
          height,
          transformOrigin: "center top",
          transform: `scale(${beatScaleX.toFixed(4)}, ${beatScaleY.toFixed(4)})`,
        }}
        onClick={onExpand}
        onMouseEnter={onMouseEnter}
        onMouseLeave={onMouseLeave}
        aria-label="Expand Aura Island"
        transition={springTransition}
        layout={!reduceMotion}
      >
        <ConcaveNotchBackdrop
          width={width}
          height={height}
          stroke={strokeColor}
          ambientRgb={isMusicPlaying ? ambientRgb : null}
          beatEnergy={isMusicPlaying ? energy : 0}
          glow={isGlow}
          comet={isComet}
        />

        <span className="notch-flush-content">
          <span className="notch-left-slot">{leftContent()}</span>

          {isEyes && !isMusicPlaying && (
            <span className="notch-eyes" aria-hidden="true">
              <span className="notch-eye" />
              <span className="notch-eye" />
            </span>
          )}

          <span className="notch-right-slot">
            {mode === "peek" && isMusicPlaying ? (
              <span className="notch-time aura-tabular">{time24}</span>
            ) : battery?.available ? (
              <BatteryIndicator battery={battery} />
            ) : (
              <span className="notch-ready-dot" aria-hidden="true" />
            )}
          </span>
        </span>
      </motion.button>
    </div>
  );
}
