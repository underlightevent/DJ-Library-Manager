import { Fragment, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { ExternalLink, ListPlus, Play, WifiOff } from "lucide-react";
import { invoke } from "../core/invoke";
import { inTauri } from "../core/api";
import { libraryRows, type TrackRow } from "../core/library";
import { watchOpenUrl, watchPreview, wishlistAdd, type WatchItem, type WishItem } from "../core/watch";
import { useAction } from "../core/keys";
import { useShortcutText } from "./Shortcuts";
import { formatDuration } from "../core/format";
import { naturalParse, parsedLabels, parsedPatch, type Parsed } from "../core/natural";
import { langLabel } from "./QuickFilters";
import type { LibraryQuery } from "../core/library";
import { SlidersHorizontal } from "lucide-react";
import { isPlaylistLink } from "./ImportPlaylistDialog";
import { HelpTip } from "./HelpUi";

/** Appariement d'un morceau extérieur à la bibliothèque (lot B1). */
export interface MatchInfo {
  status: "present" | "other_version" | "uncertain" | "missing";
  trackId: number | null;
  score: number;
  label: string | null;
}

export interface OnlineHit {
  item: WatchItem;
  album: string | null;
  year: number | null;
  durationMs: number | null;
  match: MatchInfo;
  shops: { shop: string; url: string }[];
  key: string;
}

interface LocalResults {
  library: number[];
  libraryTotal: number;
  wishlist: WishItem[];
}

async function universalLocal(text: string): Promise<LocalResults> {
  if (!inTauri) return { library: [1, 2, 3], libraryTotal: 3, wishlist: [] };
  return invoke<LocalResults>("universal_local", { text });
}

async function universalOnline(text: string, source: "deezer" | "itunes"): Promise<{ hits: OnlineHit[]; offline: boolean }> {
  if (!inTauri) {
    if (source === "itunes") return { hits: [], offline: false };
    const item: WatchItem = { rank: 0, title: text, artists: ["Artiste en ligne"], version: "Extended Mix", label: null, releaseDate: "2024", isrc: null, coverUrl: null, source: "deezer", sourceUrl: "https://www.deezer.com/", kind: "track", inLibrary: false, inWishlist: false };
    return {
      offline: false,
      hits: [
        { item, album: "Album", year: 2024, durationMs: 412000, match: { status: "missing", trackId: null, score: 0, label: null }, shops: [{ shop: "beatport", url: "https://www.beatport.com/search?q=x" }], key: "a" },
        { item: { ...item, version: null, artists: ["Artiste 1"] }, album: null, year: 2021, durationMs: 200000, match: { status: "present", trackId: 2, score: 95, label: "Artiste 1 – Morceau 2" }, shops: [], key: "b" },
      ],
    };
  }
  return invoke("universal_online", { text, source });
}

/** Statut d'appariement → classe et texte du badge. */
export function MatchBadge({ m }: { m: MatchInfo }) {
  const { t } = useTranslation();
  return (
    <span className={`match-badge match-${m.status}`} title={m.label ?? undefined}>
      {t(`matching.status.${m.status}`)}
    </span>
  );
}

type Toast = (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;

interface Props {
  text: string;
  open: boolean;
  onClose: () => void;
  onPlayTrack: (id: number) => void;
  onShowAll: () => void;
  onToast: Toast;
  /** Lecture continue active : les extraits ne passent pas en salle (lot C2). */
  previewBlocked?: () => boolean;
  /** Applique les filtres reconnus dans la phrase (lot B2). */
  onApplyFilters?: (patch: Partial<LibraryQuery>) => void;
  /** Lien de playlist collé : l'importer (lot D1). */
  onImportLink?: (url: string) => void;
}

type Entry = { kind: "nl"; p: Parsed } | { kind: "local"; id: number } | { kind: "wish"; w: WishItem } | { kind: "online"; h: OnlineHit };

/** Recherche universelle (lot B1) : bibliothèque, liste de téléchargement, catalogue en ligne. */
export function UniversalSearch(p: Props) {
  const { t } = useTranslation();
  const sc = useShortcutText();
  const [local, setLocal] = useState<LocalResults | null>(null);
  const [rows, setRows] = useState<Map<number, TrackRow>>(new Map());
  const [online, setOnline] = useState<OnlineHit[]>([]);
  const [offline, setOffline] = useState(false);
  const [loadingOnline, setLoadingOnline] = useState(false);
  const [active, setActive] = useState(0);
  const [added, setAdded] = useState<Set<string>>(new Set());
  /** Résultat en ligne dont la liste des sites (« Ouvrir dans… ») est dépliée. */
  const [shopsFor, setShopsFor] = useState<string | null>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const text = p.text.trim();
  const { i18n } = useTranslation();
  const [parsed, setParsed] = useState<Parsed | null>(null);
  useEffect(() => {
    setParsed(null);
    if (!p.open || !text) return;
    let alive = true;
    const timer = setTimeout(() => void naturalParse(text).then((x) => alive && setParsed(x?.recognized ? x : null)).catch(() => {}), 120);
    return () => {
      alive = false;
      clearTimeout(timer);
    };
  }, [text, p.open]);

  // Sections locales : tout de suite.
  useEffect(() => {
    if (!p.open || !text) return;
    let alive = true;
    void universalLocal(text).then(async (r) => {
      if (!alive) return;
      setLocal(r);
      const rs = await libraryRows(r.library);
      if (alive) setRows(new Map(rs.map((x) => [x.id, x])));
    });
    return () => {
      alive = false;
    };
  }, [text, p.open]);

  // Section en ligne : à partir de 3 caractères, 300 ms après la dernière frappe.
  useEffect(() => {
    setOnline([]);
    setOffline(false);
    if (!p.open || text.length < 3) return;
    let alive = true;
    const timer = setTimeout(() => {
      setLoadingOnline(true);
      const merge = (hits: OnlineHit[]) =>
        alive &&
        setOnline((cur) => {
          const out = [...cur];
          for (const h of hits) if (!out.some((x) => x.key === h.key)) out.push(h);
          return out;
        });
      const dz = universalOnline(text, "deezer").then((r) => {
        if (r.offline && alive) setOffline(true);
        merge(r.hits);
      });
      const it = universalOnline(text, "itunes").then((r) => merge(r.hits));
      void Promise.allSettled([dz, it]).then(() => alive && setLoadingOnline(false));
    }, 300);
    return () => {
      alive = false;
      clearTimeout(timer);
    };
  }, [text, p.open]);

  const entries: Entry[] = useMemo(
    () => [
      ...(parsed ? [{ kind: "nl" as const, p: parsed }] : []),
      ...(local?.library ?? []).map((id) => ({ kind: "local" as const, id })),
      ...(local?.wishlist ?? []).map((w) => ({ kind: "wish" as const, w })),
      ...online.map((h) => ({ kind: "online" as const, h })),
    ],
    [local, online, parsed],
  );
  useEffect(() => setActive(0), [text]);

  const preview = async (item: WatchItem, key: string) => {
    if (p.previewBlocked?.()) {
      p.onToast(t("continuous.previewBlocked"), undefined, "error");
      return;
    }
    try {
      const r = await watchPreview(item, `u:${key}`);
      if (!r) p.onToast(t("universal.noPreview"));
    } catch {
      p.onToast(t("universal.noPreview"));
    }
  };
  const addWish = async (h: OnlineHit) => {
    await wishlistAdd([h.item]);
    setAdded((s) => new Set(s).add(h.key));
    p.onToast(t("universal.addedWishlist", { title: h.item.title }));
  };
  const run = (e: Entry | undefined) => {
    if (!e) return;
    if (e.kind === "nl") p.onApplyFilters?.(parsedPatch(e.p));
    else if (e.kind === "local") p.onPlayTrack(e.id);
    else if (e.kind === "online") void preview(e.h.item, e.h.key);
    else void preview(e.w, `w${e.w.id}`);
  };

  // Clavier : flèches d'une section à l'autre, Entrée lit, raccourci du registre : liste de téléchargement.
  useEffect(() => {
    if (!p.open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        setActive((a) => Math.max(0, Math.min(entries.length - 1, a + (e.key === "ArrowDown" ? 1 : -1))));
      } else if (e.key === "Enter" && entries.length) {
        e.preventDefault();
        run(entries[active]);
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  });
  useAction(
    "search.addWishlist",
    () => {
      const e = entries[active];
      if (e?.kind === "online") void addWish(e.h);
    },
    p.open,
  );
  useEffect(() => {
    listRef.current?.querySelector(`[data-idx="${active}"]`)?.scrollIntoView({ block: "nearest" });
  }, [active]);

  if (!p.open || !text) return null;
  let idx = -1;
  const nextIdx = () => ++idx;
  const nlIdx = parsed ? nextIdx() : -1;
  return (
    <div className="universal" role="listbox" aria-label={t("universal.title")} ref={listRef} onMouseDown={(e) => e.preventDefault()}>
      {isPlaylistLink(text) && (
        <div className="u-row u-nl" role="option" aria-selected={false} onClick={() => p.onImportLink?.(text)}>
          <ListPlus size={14} aria-hidden />
          <span>{t("plImport.fromSearch")}</span>
        </div>
      )}
      {parsed && (
        <div data-idx={nlIdx} className={`u-row u-nl${nlIdx === active ? " active" : ""}`} role="option" aria-selected={nlIdx === active} onClick={() => p.onApplyFilters?.(parsedPatch(parsed))}>
          <SlidersHorizontal size={14} aria-hidden />
          <span>
            {t("natural.apply")} <strong>{parsedLabels(parsed, (k, o) => t(k, o ?? {}), (c) => langLabel(c, i18n.language)).join(" · ")}</strong>
            {parsed.rest && <span className="muted"> — {t("natural.rest", { words: parsed.rest })}</span>}
          </span>
          <span className="muted small u-enter">{t("natural.enter")}</span>
          <HelpTip id="naturalSearch" />
        </div>
      )}
      <section>
        <h3>
          {t("universal.library")} <span className="muted small">{local ? local.libraryTotal : "…"}</span>
          {local && local.libraryTotal > local.library.length && (
            <button className="link-btn small" onClick={p.onShowAll}>{t("universal.showAll", { count: local.libraryTotal })}</button>
          )}
        </h3>
        {local?.library.length === 0 && <p className="muted small">{t("universal.noneLocal")}</p>}
        {(local?.library ?? []).map((id) => {
          const r = rows.get(id);
          const i = nextIdx();
          return (
            <div key={id} data-idx={i} className={`u-row${i === active ? " active" : ""}`} role="option" aria-selected={i === active} onClick={() => p.onPlayTrack(id)}>
              <Play size={14} aria-hidden />
              <span className="u-title">{r ? `${r.title ?? r.fileName}${r.version ? ` (${r.version})` : ""}` : "…"}</span>
              <span className="muted small">{r?.mainArtist ?? ""}</span>
            </div>
          );
        })}
      </section>
      {(local?.wishlist.length ?? 0) > 0 && (
        <section>
          <h3>{t("universal.wishlist")}</h3>
          {local!.wishlist.map((w) => {
            const i = nextIdx();
            return (
              <div key={w.id} data-idx={i} className={`u-row${i === active ? " active" : ""}`} role="option" aria-selected={i === active}>
                <button className="icon-btn" aria-label={t("universal.preview")} onClick={() => void preview(w, `w${w.id}`)}><Play size={14} aria-hidden /></button>
                <span className="u-title">{w.title}{w.version ? ` (${w.version})` : ""}</span>
                <span className="muted small">{w.artists.join(", ")}</span>
                <span className="match-badge">{t(`universal.wishStatus.${w.status}`)}</span>
              </div>
            );
          })}
        </section>
      )}
      <section>
        <h3>
          {t("universal.online")} <HelpTip id="matching" /> {loadingOnline && <span className="muted small">{t("universal.searching")}</span>}
        </h3>
        {offline && (
          <p className="muted small"><WifiOff size={12} aria-hidden /> {t("universal.offline")}</p>
        )}
        {!offline && text.length < 3 && <p className="muted small">{t("universal.minChars")}</p>}
        {!offline && text.length >= 3 && !loadingOnline && online.length === 0 && <p className="muted small">{t("universal.noneOnline")}</p>}
        {online.map((h) => {
          const i = nextIdx();
          const inList = added.has(h.key) || h.item.inWishlist;
          // Liste de boutons plutôt qu'une liste déroulante : celle-ci prenait le curseur du
          // champ de recherche, ce qui refermait la fenêtre avant le choix (et le clic était bloqué).
          const links = [
            ...(h.item.sourceUrl ? [{ label: h.item.source === "itunes" ? "Apple Music" : "Deezer", url: h.item.sourceUrl }] : []),
            ...h.shops.map((s) => ({ label: s.shop[0].toUpperCase() + s.shop.slice(1), url: s.url })),
          ];
          const shopsOpen = shopsFor === h.key;
          return (
            <Fragment key={h.key}>
            <div data-idx={i} className={`u-row u-online${i === active ? " active" : ""}`} role="option" aria-selected={i === active}>
              {h.item.coverUrl ? <img className="u-cover" src={h.item.coverUrl} alt="" loading="lazy" /> : <span className="u-cover" />}
              <span className="u-main">
                <span className="u-title">{h.item.title}{h.item.version ? ` (${h.item.version})` : ""}</span>
                <span className="muted small">
                  {h.item.artists.join(", ")}
                  {h.album ? ` · ${h.album}` : ""}
                  {h.year ? ` · ${h.year}` : ""}
                  {h.durationMs ? ` · ${formatDuration(h.durationMs)}` : ""} · {h.item.source === "itunes" ? "iTunes" : "Deezer"}
                </span>
              </span>
              <MatchBadge m={h.match} />
              <button className="icon-btn" aria-label={t("universal.preview")} title={t("universal.preview")} onClick={() => void preview(h.item, h.key)}><Play size={14} aria-hidden /></button>
              <button className="btn btn-small" disabled={inList} onClick={() => void addWish(h)} title={`${t("universal.addWishlist")} (${sc("search.addWishlist")})`}>
                <ListPlus size={14} aria-hidden /> {inList ? t("universal.inWishlist") : t("universal.addWishlistShort")}
              </button>
              {links.length > 0 && (
                <button className="btn btn-small u-shop" aria-expanded={shopsOpen} onClick={() => setShopsFor(shopsOpen ? null : h.key)}>
                  <ExternalLink size={14} aria-hidden /> {t("universal.openStore")}
                </button>
              )}
            </div>
            {shopsOpen && (
              <div className="u-shops" role="group" aria-label={t("universal.openStore")}>
                {links.map((l) => (
                  <button
                    key={l.url}
                    className="btn btn-small"
                    onClick={() => {
                      setShopsFor(null);
                      watchOpenUrl(l.url).catch(() => p.onToast(t("universal.openFailed"), undefined, "error"));
                    }}
                  >
                    {l.label}
                  </button>
                ))}
              </div>
            )}
            </Fragment>
          );
        })}
      </section>
      <p className="u-foot muted small">{t("universal.keys", { add: sc("search.addWishlist") })}</p>
    </div>
  );
}
