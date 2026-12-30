import { useEffect, useRef, useState, type KeyboardEvent, type MouseEvent } from "react";
import { useTranslation } from "react-i18next";
import { ListEnd, Music, Pause, Play, Repeat, Repeat1, Shuffle, SkipBack, SkipForward, Users, Volume1, Volume2, VolumeX } from "lucide-react";
import type { TrackRow } from "../core/library";
import type { PlayerState } from "../core/player";
import { waveform } from "../core/player";
import { trackCover } from "../core/edit";
import { structureGet, type Structure } from "../core/prep";
import { formatDuration, formatKey } from "../core/format";

/** Texte qui défile doucement (aller-retour) quand il est trop long pour sa place. */
function Marquee({ className, title, children }: { className: string; title?: string; children: React.ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  const inner = useRef<HTMLSpanElement>(null);
  const [shift, setShift] = useState(0);
  useEffect(() => {
    const measure = () => {
      const b = box.current;
      const i = inner.current;
      if (b && i) setShift(Math.max(0, Math.ceil(i.scrollWidth - b.clientWidth)));
    };
    measure();
    const ro = new ResizeObserver(measure);
    if (box.current) ro.observe(box.current);
    return () => ro.disconnect();
  }, [children]);
  return (
    <div ref={box} className={`${className} marquee${shift > 0 ? " moving" : ""}`} title={title}>
      <span ref={inner} style={shift > 0 ? ({ "--shift": `-${shift}px`, "--dur": `${Math.max(6, shift / 18 + 4)}s` } as React.CSSProperties) : undefined}>
        {children}
      </span>
    </div>
  );
}

/** Modes de lecture du lecteur du bas. */
export interface PlayModes {
  repeat: "off" | "all" | "one";
  shuffle: boolean;
  /** Enchaîner automatiquement sur le morceau suivant à la fin. */
  autoNext: boolean;
}

interface Props {
  state: PlayerState;
  track: TrackRow | null;
  onToggle: () => void;
  onPrev: () => void;
  onNext: () => void;
  modes: PlayModes;
  onRepeat: () => void;
  onShuffle: () => void;
  onAutoNext: () => void;
  /** Titres similaires : la suite vient de cette liste (artiste, genre, année). */
  similar: boolean;
  /** Absent : bouton grisé (extrait, lecture continue…). */
  onSimilar?: () => void;
  /** Outil BPM (taper en rythme) pour le morceau en lecture. */
  onBpmTap: () => void;
  /** Clic sur le titre ou la pochette : montre le morceau dans la bibliothèque. */
  onShowTrack: (id: number) => void;
  onSeek: (ms: number) => void;
  onVolume: (v: number) => void;
  keyNotation: "camelot" | "musical";
}

/** Forme d'onde cliquable, dessinée sur un canevas (rapide, même sur des écrans larges). */
function Waveform({ trackId, seekable, position, duration, onSeek }: { trackId: number | null; seekable: boolean; position: number; duration: number; onSeek: (ms: number) => void }) {
  const { t } = useTranslation();
  const canvas = useRef<HTMLCanvasElement>(null);
  const [peaks, setPeaks] = useState<number[] | null>(null);
  const [hover, setHover] = useState<number | null>(null);
  const [st, setSt] = useState<Structure | null>(null);

  useEffect(() => {
    setPeaks(null);
    setSt(null);
    if (trackId == null) return;
    let stale = false;
    void waveform(trackId).then((w) => !stale && setPeaks(w));
    void structureGet(trackId).then((s) => !stale && setSt(s)).catch(() => {});
    return () => {
      stale = true;
    };
  }, [trackId]);

  // Dessin : partie jouée en couleur d'accent, le reste en couleur de bordure.
  useEffect(() => {
    const c = canvas.current;
    if (!c) return;
    const dpr = window.devicePixelRatio || 1;
    const w = c.clientWidth;
    const h = c.clientHeight;
    if (c.width !== Math.round(w * dpr) || c.height !== Math.round(h * dpr)) {
      c.width = Math.round(w * dpr);
      c.height = Math.round(h * dpr);
    }
    const ctx = c.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);
    const styles = getComputedStyle(c);
    const played = styles.getPropertyValue("--color-accent").trim() || "#4f46e5";
    const rest = styles.getPropertyValue("--color-border").trim() || "#e7e5e4";
    const ratio = duration > 0 ? position / duration : 0;
    const bars = Math.max(1, Math.floor(w / 3));
    for (let i = 0; i < bars; i++) {
      const x = i * 3;
      const v = peaks ? peaks[Math.floor((i / bars) * peaks.length)] / 255 : 0.08;
      const bh = Math.max(2, v * (h - 4));
      ctx.fillStyle = i / bars < ratio ? played : rest;
      ctx.fillRect(x, (h - bh) / 2, 2, bh);
    }
    // Sections (fine bande en bas) et repères directs (petits triangles en haut).
    if (st && duration > 0) {
      for (const sec of st.sections) {
        ctx.fillStyle = styles.getPropertyValue(`--section-${sec.kind === "main" ? "intro" : sec.kind}`).trim() || rest;
        ctx.fillRect((sec.startMs / duration) * w, h - 3, ((sec.endMs - sec.startMs) / duration) * w, 3);
      }
      ctx.fillStyle = styles.getPropertyValue("--color-text").trim() || "#000";
      for (const c of st.cues) {
        if (c.hot == null) continue;
        const x = (c.ms / duration) * w;
        ctx.beginPath();
        ctx.moveTo(x - 4, 0);
        ctx.lineTo(x + 4, 0);
        ctx.lineTo(x, 5);
        ctx.fill();
      }
    }
    if (hover != null) {
      ctx.fillStyle = styles.getPropertyValue("--color-text").trim() || "#000";
      ctx.fillRect(hover * w, 0, 1, h);
    }
  }, [peaks, position, duration, hover, st]);

  const ratioAt = (e: MouseEvent<HTMLCanvasElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    return Math.min(1, Math.max(0, (e.clientX - r.left) / r.width));
  };
  const onKey = (e: KeyboardEvent) => {
    if (e.key === "ArrowLeft") onSeek(Math.max(0, position - 10_000));
    else if (e.key === "ArrowRight") onSeek(Math.min(duration, position + 10_000));
    else return;
    e.preventDefault();
    e.stopPropagation();
  };
  return (
    <canvas
      ref={canvas}
      className="waveform-canvas"
      role="slider"
      tabIndex={seekable ? 0 : -1}
      aria-label={t("player.position")}
      aria-valuemin={0}
      aria-valuemax={Math.round(duration / 1000)}
      aria-valuenow={Math.round(position / 1000)}
      aria-valuetext={`${formatDuration(position)} / ${formatDuration(duration)}`}
      onClick={(e) => seekable && duration > 0 && onSeek(ratioAt(e) * duration)}
      onMouseMove={(e) => setHover(ratioAt(e))}
      onMouseLeave={() => setHover(null)}
      onKeyDown={onKey}
    />
  );
}

export function PlayerBar({ state, track, onToggle, onPrev, onNext, modes, onRepeat, onShuffle, onAutoNext, similar, onSimilar, onBpmTap, onShowTrack, onSeek, onVolume, keyNotation }: Props) {
  const { t, i18n } = useTranslation();
  const [cover, setCover] = useState<string | null>(null);
  const [showVolume, setShowVolume] = useState(false);
  useEffect(() => {
    setCover(null);
    if (!track || track.coverCount === 0) return;
    let stale = false;
    void trackCover(track.id, 96).then((c) => !stale && setCover(c));
    return () => {
      stale = true;
    };
  }, [track?.id, track?.coverCount]);

  const VolIcon = state.volume === 0 ? VolumeX : state.volume < 0.5 ? Volume1 : Volume2;
  const ext = state.external ?? null;
  const has = state.trackId != null || ext != null;
  const shownCover = ext ? ext.coverUrl : cover;
  return (
    <footer className="player" aria-label={t("player.label")}>
      <div className={`player-cover${track && !ext ? " clickable" : ""}`} aria-hidden onClick={track && !ext ? () => onShowTrack(track.id) : undefined}>
        {shownCover ? <img src={shownCover} alt="" /> : <Music size={20} />}
      </div>
      <div className="player-info">
        {ext ? (
          <>
            <Marquee className="player-title" title={ext.title}>
              {ext.title}
              {ext.version && <span className="muted"> ({ext.version})</span>}
            </Marquee>
            <Marquee className="player-artist muted">
              {ext.service === "transition" ? t("prep.transitionLabel") : ext.service === "djeditLoop" ? t("prep.djedit.loopLabel") : ext.service === "djeditPreview" ? t("prep.djedit.previewLabel") : ext.service === "silenceBefore" ? t("player.silenceBefore") : ext.service === "silenceAfter" ? t("player.silenceAfter") : ext.service === "file" ? <>{ext.artists.length ? `${ext.artists.join(", ")} · ` : ""}{t("openWith.fileLabel")}</> : <>{ext.artists.join(", ")} · {t("player.preview", { service: t(`watch.sites.${ext.service}`, { defaultValue: ext.service }) })}</>}
            </Marquee>
          </>
        ) : track ? (
          <button type="button" className="player-open" onClick={() => onShowTrack(track.id)} title={t("player.showInLibrary")} aria-label={`${track.title ?? track.fileName} : ${t("player.showInLibrary")}`}>
            <Marquee className="player-title">
              {track.title ?? track.fileName}
              {track.version && <span className="muted"> ({track.version})</span>}
            </Marquee>
            <Marquee className="player-artist muted">{track.artists.join(", ")}</Marquee>
          </button>
        ) : (
          <span className="muted">{state.error ? t(`player.errors.${state.error}`, { defaultValue: t("player.errors.unreadable") }) : t("player.nothing")}</span>
        )}
      </div>
      {track && !ext && (
        <div className="player-facts" aria-label={t("player.facts")}>
          <span className="player-fact" title={t("player.bpm")}>
            <strong className="tabular">{track.bpm ? (Math.round(track.bpm * 10) / 10).toLocaleString(i18n.language) : "—"}</strong>
            <small>BPM</small>
          </span>
          <span className="player-fact" title={t("player.key")}>
            <strong>{track.key ? formatKey(track.key, keyNotation) : "—"}</strong>
            <small>{t("player.keyShort")}</small>
          </span>
        </div>
      )}
      <div className="player-controls">
        <button className="icon-btn" onClick={onPrev} disabled={!has} aria-label={t("player.previous")} title={`${t("player.previous")} (Maj+←)`}>
          <SkipBack size={20} aria-hidden />
        </button>
        <button className="icon-btn play-btn" onClick={onToggle} disabled={!has} aria-label={state.playing ? t("player.pause") : t("player.play")} title={`${state.playing ? t("player.pause") : t("player.play")} (${t("player.space")})`}>
          {state.playing ? <Pause size={20} aria-hidden /> : <Play size={20} aria-hidden />}
        </button>
        <button className="icon-btn" onClick={onNext} disabled={!has} aria-label={t("player.next")} title={`${t("player.next")} (Maj+→)`}>
          <SkipForward size={20} aria-hidden />
        </button>
      </div>
      <div className="player-modes">
        <button className={`icon-btn${similar ? " active" : ""}`} onClick={onSimilar} disabled={!onSimilar} aria-pressed={similar} aria-label={t("player.similar")} title={t(similar ? "player.similarOn" : "player.similarOff")}>
          <Users size={17} aria-hidden />
        </button>
        <button className="btn btn-small bpm-open" onClick={onBpmTap} disabled={state.trackId == null} title={t("bpmTap.open")}>
          BPM
        </button>
        <button className={`icon-btn${modes.shuffle ? " active" : ""}`} onClick={onShuffle} aria-pressed={modes.shuffle} aria-label={t("player.shuffle")} title={t(modes.shuffle ? "player.shuffleOn" : "player.shuffleOff")}>
          <Shuffle size={17} aria-hidden />
        </button>
        <button className={`icon-btn${modes.repeat !== "off" ? " active" : ""}`} onClick={onRepeat} aria-pressed={modes.repeat !== "off"} aria-label={t("player.repeat")} title={t(`player.repeatMode.${modes.repeat}`)}>
          {modes.repeat === "one" ? <Repeat1 size={17} aria-hidden /> : <Repeat size={17} aria-hidden />}
        </button>
        <button className={`icon-btn${modes.autoNext ? " active" : ""}`} onClick={onAutoNext} aria-pressed={modes.autoNext} aria-label={t("player.autoNext")} title={t(modes.autoNext ? "player.autoNextOn" : "player.autoNextOff")}>
          <ListEnd size={17} aria-hidden />
        </button>
      </div>
      <div className="waveform">
        <span className="time tabular">{formatDuration(state.positionMs)}</span>
        <Waveform trackId={ext ? null : state.trackId} seekable={has} position={state.positionMs} duration={state.durationMs} onSeek={onSeek} />
        <span className="time tabular">{formatDuration(state.durationMs)}</span>
      </div>
      <div className="popover-anchor volume">
        <button className="icon-btn" onClick={() => setShowVolume((v) => !v)} aria-label={t("player.volume")} aria-expanded={showVolume} title={t("player.volume")}>
          <VolIcon size={20} aria-hidden />
        </button>
        {showVolume && (
          <>
            <div className="menu-backdrop" onClick={() => setShowVolume(false)} />
            <div className="volume-popover">
              <input
                type="range"
                min={0}
                max={100}
                value={Math.round(state.volume * 100)}
                onChange={(e) => onVolume(Number(e.target.value) / 100)}
                aria-label={t("player.volume")}
              />
            </div>
          </>
        )}
      </div>
    </footer>
  );
}
