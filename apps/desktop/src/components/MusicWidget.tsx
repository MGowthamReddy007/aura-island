import { useEffect, useMemo, useRef, useState, type MouseEvent } from "react";
import {
  Disc3,
  Pause,
  Play,
  RotateCcw,
  RotateCw,
  SkipBack,
  SkipForward,
} from "lucide-react";
import { formatDuration, useMediaTimerStore } from "../store/mediaTimerStore";

const SEEK_STEP_MS = 10_000;

export function MusicWidget() {
  const {
    media,
    mediaSyncedAtMs,
    lyrics,
    lyricsLoading,
    sendMediaCommand,
    seekMedia,
  } = useMediaTimerStore();
  const [nowMs, setNowMs] = useState(() => performance.now());
  const activeLyricRef = useRef<HTMLParagraphElement | null>(null);

  const isPlaying = media.status === "playing";

  useEffect(() => {
    setNowMs(performance.now());
    if (!isPlaying || !media.hasSession) {
      return;
    }
    const id = window.setInterval(() => {
      setNowMs(performance.now());
    }, 200);
    return () => window.clearInterval(id);
  }, [isPlaying, media.hasSession, mediaSyncedAtMs]);

  const elapsedSinceSync = isPlaying ? Math.max(0, nowMs - mediaSyncedAtMs) : 0;
  const rawPosMs = media.positionMs + elapsedSinceSync;
  const displayPosMs =
    media.durationMs > 0 ? Math.min(rawPosMs, media.durationMs) : rawPosMs;

  const activeLyricIndex = useMemo(() => {
    if (!lyrics?.synced.length) return -1;
    let idx = -1;
    for (let i = 0; i < lyrics.synced.length; i += 1) {
      if (lyrics.synced[i].timeMs <= displayPosMs + 200) {
        idx = i;
      } else {
        break;
      }
    }
    return idx;
  }, [lyrics, displayPosMs]);

  useEffect(() => {
    activeLyricRef.current?.scrollIntoView({
      block: "center",
      behavior: "smooth",
    });
  }, [activeLyricIndex]);

  if (!media.hasSession) {
    return (
      <div className="island-placeholder-card">
        <div>
          <h1 className="island-placeholder-title">Nothing playing</h1>
          <p className="island-placeholder-copy">
            Start music or video in Spotify, Edge, Chrome, or any Windows media app to see artwork, timeline, and synced lyrics here.
          </p>
        </div>
        <div className="island-placeholder-footer">
          <span>Windows System Media Session</span>
          <span>LRCLIB Synced Lyrics</span>
        </div>
      </div>
    );
  }

  const progress =
    media.durationMs > 0
      ? Math.min(100, (displayPosMs / media.durationMs) * 100)
      : 0;
  const remainingMs = Math.max(0, media.durationMs - displayPosMs);

  const handleTimelineClick = (event: MouseEvent<HTMLDivElement>) => {
    if (media.durationMs <= 0) return;
    const rect = event.currentTarget.getBoundingClientRect();
    if (rect.width <= 0) return;
    const ratio = Math.min(1, Math.max(0, (event.clientX - rect.left) / rect.width));
    void seekMedia(undefined, Math.round(ratio * media.durationMs));
  };

  return (
    <div className="widget-card music-split-card">
      <div className="music-left-pane">
        <div className="music-hero-row">
          {media.thumbnailDataUrl ? (
            <img
              src={media.thumbnailDataUrl}
              alt={media.title || "Album art"}
              className="music-album-img"
            />
          ) : (
            <div
              className={`music-album-fallback ${isPlaying ? "media-art--playing" : ""}`}
              aria-hidden="true"
            >
              <Disc3 size={24} />
            </div>
          )}

          <div className="media-meta">
            <h1 className="music-title-2line" title={media.title}>
              {media.title || "Untitled media"}
            </h1>
            <p className="media-artist" title={media.artist}>
              {media.artist || media.sourceApp || "Unknown artist"}
            </p>
          </div>
        </div>

        <div className="media-timeline">
          <div
            className={`progress-track progress-track--music ${media.durationMs > 0 ? "progress-track--seekable" : ""}`}
            role="slider"
            tabIndex={0}
            aria-label="Seek playback timeline"
            aria-valuemin={0}
            aria-valuemax={Math.round(media.durationMs / 1000)}
            aria-valuenow={Math.round(displayPosMs / 1000)}
            onClick={handleTimelineClick}
            onKeyDown={(e) => {
              if (e.key === "ArrowLeft") {
                e.preventDefault();
                e.stopPropagation();
                void seekMedia(-SEEK_STEP_MS);
              } else if (e.key === "ArrowRight") {
                e.preventDefault();
                e.stopPropagation();
                void seekMedia(SEEK_STEP_MS);
              }
            }}
          >
            <div
              key={`${media.title}-${media.durationMs}`}
              className="progress-fill progress-fill--music"
              style={{ width: `${progress}%` }}
            />
          </div>

          <div className="media-time-row aura-tabular">
            <span>{formatDuration(displayPosMs / 1000)}</span>
            <span>
              {media.durationMs > 0
                ? `-${formatDuration(remainingMs / 1000)}`
                : "--:--"}
            </span>
          </div>
        </div>

        <div className="media-controls">
          <button
            type="button"
            className="music-transport-btn"
            aria-label="Previous track"
            title="Previous track"
            onClick={() => void sendMediaCommand("previous")}
          >
            <SkipBack size={15} aria-hidden="true" />
          </button>

          <button
            type="button"
            className="music-transport-btn music-transport-btn--seek aura-tabular"
            aria-label="Rewind 10 seconds"
            title="Back 10s"
            onClick={() => void seekMedia(-SEEK_STEP_MS)}
          >
            <RotateCcw size={12} aria-hidden="true" />
            <span>10</span>
          </button>

          <button
            type="button"
            className="music-play-circle"
            aria-label={isPlaying ? "Pause playback" : "Resume playback"}
            onClick={() => void sendMediaCommand("play_pause")}
          >
            {isPlaying ? (
              <Pause size={18} fill="currentColor" aria-hidden="true" />
            ) : (
              <Play size={18} fill="currentColor" aria-hidden="true" />
            )}
          </button>

          <button
            type="button"
            className="music-transport-btn music-transport-btn--seek aura-tabular"
            aria-label="Skip forward 10 seconds"
            title="Forward 10s"
            onClick={() => void seekMedia(SEEK_STEP_MS)}
          >
            <span>10</span>
            <RotateCw size={12} aria-hidden="true" />
          </button>

          <button
            type="button"
            className="music-transport-btn"
            aria-label="Next track"
            title="Next track"
            onClick={() => void sendMediaCommand("next")}
          >
            <SkipForward size={15} aria-hidden="true" />
          </button>
        </div>
      </div>

      <div className="music-lyrics-pane">
        {lyricsLoading ? (
          <div className="lyrics-empty">
            <div className={`eq-bars ${isPlaying ? "eq-bars--active" : ""}`} aria-hidden="true">
              <span />
              <span />
              <span />
              <span />
              <span />
            </div>
            <p className="lyrics-empty-title">Finding lyrics...</p>
          </div>
        ) : lyrics?.synced.length ? (
          <div className="lyrics-scroll">
            {lyrics.synced.map((line, i) => {
              const active = i === activeLyricIndex;
              return (
                <p
                  key={`${line.timeMs}-${i}`}
                  ref={active ? activeLyricRef : null}
                  className={`lyric-line ${active ? "lyric-line--active" : ""}`}
                >
                  {line.text}
                </p>
              );
            })}
          </div>
        ) : lyrics?.plain ? (
          <div className="lyrics-scroll">
            <p className="lyric-plain">{lyrics.plain}</p>
          </div>
        ) : (
          <div className="lyrics-empty">
            <div className={`eq-bars ${isPlaying ? "eq-bars--active" : ""}`} aria-hidden="true">
              <span />
              <span />
              <span />
              <span />
              <span />
            </div>
            <p className="lyrics-empty-title">No lyrics for this one</p>
            <p className="lyrics-empty-sub">Just the music. Sit back and enjoy it.</p>
          </div>
        )}
      </div>
    </div>
  );
}
