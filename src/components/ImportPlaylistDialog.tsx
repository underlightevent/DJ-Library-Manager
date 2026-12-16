import { askText } from "../core/dialogs";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { invoke } from "../core/invoke";
import { FileUp, Search } from "lucide-react";
import { Modal } from "./Modal";
import { MatchBadge, type MatchInfo } from "./UniversalSearch";
import { inTauri } from "../core/api";
import { libraryQuery, libraryRows, emptyQuery, type TrackRow } from "../core/library";
import { playlistCreate } from "../core/rekordbox";
import { streamingAccounts, streamingPlaylists, wishlistAdd, type LinkedAccount, type TidalPlaylist, type WatchItem } from "../core/watch";
import { pickSave } from "../core/rekordbox";
import { writeTextFile } from "../core/files";

interface ImportItem {
  title: string;
  artists: string[];
  version: string | null;
  isrc: string | null;
  durationMs: number | null;
  raw: string;
  match: MatchInfo;
}

interface ImportResult {
  service: string;
  name: string;
  items: ImportItem[];
  addedSince: string[];
  removedSince: string[];
  reimport: boolean;
  /** Identifiant de la source (pour la suivre). */
  source?: string;
  hint: string | null;
}

/** Playlist externe suivie (0.9.40). */
interface Followed {
  source: string;
  name: string;
  playlistId: number;
  checkedAt: number;
}
const followable = (s?: string) => !!s && /^(account:|https?:\/\/)/.test(s);
async function importFollow(source: string, name: string, playlistId: number | null, known: number[] = []): Promise<void> {
  if (!inTauri) return;
  await invoke("import_follow", { source, name, playlistId, known });
}
async function importFollowed(): Promise<Followed[]> {
  if (!inTauri) return [];
  return invoke<Followed[]>("import_followed");
}

type ImportArgs = { url?: string; text?: string; path?: string; service?: string; playlistId?: string };

async function playlistImport(args: ImportArgs): Promise<ImportResult> {
  if (!inTauri) {
    const lines = (args.text ?? "Daft Punk - One More Time\nCalvin Harris - Summer (Radio Edit)\nInconnu - Rien").split("\n").filter(Boolean);
    const st: MatchInfo["status"][] = ["present", "other_version", "missing", "uncertain"];
    return {
      service: args.service ?? (args.url ? "deezer" : "text"),
      name: args.service ? "Warm-up" : "Démo",
      reimport: false,
      addedSince: [],
      removedSince: [],
      hint: args.url?.includes("apple") ? "apple_no_token" : null,
      items: lines.map((l, i) => {
        const [a, t] = l.split(" - ");
        return { title: t ?? l, artists: [a], version: null, isrc: null, durationMs: null, raw: l, match: { status: st[i % 4], trackId: i % 4 === 2 ? null : i + 1, score: 90, label: i % 4 === 2 ? null : `Artiste ${i} – Morceau ${i + 1}` } };
      }),
    };
  }
  return invoke<ImportResult>("playlist_import", { url: args.url ?? null, text: args.text ?? null, path: args.path ?? null, service: args.service ?? null, playlistId: args.playlistId ?? null });
}

async function pickPlaylistFile(title: string): Promise<string | null> {
  if (!inTauri) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const r = await open({ title, multiple: false, directory: false, filters: [{ name: "Playlist", extensions: ["csv", "txt", "m3u", "m3u8"] }] });
  return typeof r === "string" ? r : null;
}

type Toast = (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;

/** Import de playlists externes (lot D1). */
export function ImportPlaylistDialog({ initialUrl, initialAccount, onClose, onToast }: { initialUrl?: string; initialAccount?: { service: string; id: string }; onClose: () => void; onToast: Toast }) {
  const { t } = useTranslation();
  const [url, setUrl] = useState(initialUrl ?? "");
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [res, setRes] = useState<ImportResult | null>(null);
  const [follow, setFollow] = useState(true);
  const [followedList, setFollowedList] = useState<Followed[]>([]);
  useEffect(() => void importFollowed().then(setFollowedList).catch(() => {}), []);
  const [ytKey, setYtKey] = useState("");
  const [fix, setFix] = useState<number | null>(null);
  const [fixSearch, setFixSearch] = useState("");
  const [fixFound, setFixFound] = useState<TrackRow[]>([]);
  // Comptes de streaming liés : choisir une de ses playlists et l'importer.
  const [accounts, setAccounts] = useState<LinkedAccount[] | null>(null);
  const [accSel, setAccSel] = useState(initialAccount?.service ?? "");
  const [accLists, setAccLists] = useState<TidalPlaylist[] | null>(null);
  const [accBusy, setAccBusy] = useState(false);

  useEffect(() => {
    void streamingAccounts()
      .then((a) => {
        setAccounts(a);
        setAccSel((s) => s || a[0]?.service || "");
      })
      .catch(() => setAccounts([]));
  }, []);
  const showAccountLists = async () => {
    if (!accSel) return;
    setAccBusy(true);
    try {
      setAccLists(await streamingPlaylists(accSel));
    } catch {
      onToast(t("plImport.accountError"), undefined, "error");
    } finally {
      setAccBusy(false);
    }
  };

  const run = async (args: ImportArgs) => {
    setBusy(true);
    try {
      setRes(await playlistImport(args));
    } catch {
      onToast(t("plImport.error"), undefined, "error");
    } finally {
      setBusy(false);
    }
  };
  useEffect(() => {
    if (initialAccount) void run({ service: initialAccount.service, playlistId: initialAccount.id });
    else if (initialUrl) void run({ url: initialUrl });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  useEffect(() => {
    if (!fixSearch.trim()) return setFixFound([]);
    let alive = true;
    const h = setTimeout(async () => {
      const ids = await libraryQuery({ ...emptyQuery, search: fixSearch });
      const rows = await libraryRows(ids.slice(0, 8));
      if (alive) setFixFound(rows);
    }, 200);
    return () => {
      alive = false;
      clearTimeout(h);
    };
  }, [fixSearch]);

  const items = res?.items ?? [];
  const missing = items.filter((i) => i.match.status === "missing");
  const present = items.filter((i) => i.match.status === "present" && i.match.trackId != null);
  const count = (s: MatchInfo["status"]) => items.filter((i) => i.match.status === s).length;
  const label = (i: ImportItem) => `${i.artists.join(", ")} – ${i.title}${i.version ? ` (${i.version})` : ""}`;

  const toWishlist = async () => {
    const list: WatchItem[] = missing.map((i) => ({ rank: 0, title: i.title, artists: i.artists, version: i.version, label: null, releaseDate: null, isrc: i.isrc, coverUrl: null, source: res?.service ?? "import", sourceUrl: url || null, kind: "track", inLibrary: false, inWishlist: false }));
    const n = await wishlistAdd(list);
    onToast(t("plImport.addedWishlist", { count: n }));
  };
  const toPlaylist = async () => {
    const name = await askText({ title: t("plImport.playlistName"), initial: res?.name || t("plImport.defaultName") });
    if (!name?.trim()) return;
    const ids = present.map((i) => i.match.trackId!);
    const pid = await playlistCreate(name.trim(), null, ids);
    onToast(t("plImport.playlistCreated", { name: name.trim(), count: present.length }));
    if (follow && followable(res?.source)) {
      await importFollow(res!.source!, name.trim(), pid, ids);
      setFollowedList(await importFollowed());
    }
  };
  const report = async () => {
    const p = await pickSave(t("plImport.report"), `${res?.name || "rapport"}.csv`, "csv", "CSV");
    if (!p) return;
    const q = (x: string) => `"${x.replace(/"/g, '""')}"`;
    const csv = [`${q(t("plImport.colStatus"))};${q(t("plImport.colWanted"))};${q(t("plImport.colFound"))}`, ...items.map((i) => `${q(t(`matching.status.${i.match.status}`))};${q(label(i))};${q(i.match.label ?? "")}`)].join("\n");
    await writeTextFile(p, "﻿" + csv + "\n");
    onToast(t("plImport.reportSaved"));
  };

  return (
    <Modal wide title={t("plImport.title")} onClose={onClose}>
      <div className="pl-import">
        <div className="pl-accounts">
          <strong className="small">{t("plImport.fromAccount")}</strong>
          {accounts && accounts.length === 0 && <p className="small muted">{t("plImport.noAccount")}</p>}
          {accounts && accounts.length > 0 && (
            <div className="folder-actions">
              <select className="text-input" value={accSel} onChange={(e) => { setAccSel(e.target.value); setAccLists(null); }} aria-label={t("plImport.fromAccount")}>
                {accounts.map((a) => (
                  <option key={a.service} value={a.service}>{a.name}{a.user ? ` (${a.user})` : ""}</option>
                ))}
              </select>
              <button className="btn" disabled={accBusy || !accSel} onClick={() => void showAccountLists()}>{accBusy ? t("plImport.reading") : t("plImport.showPlaylists")}</button>
            </div>
          )}
          {accLists && (accLists.length ? (
            <ul className="pl-account-lists small">
              {accLists.map((p) => (
                <li key={p.id}>
                  <span>{p.name} <span className="muted">· {t("playlists.count", { count: p.count })}</span></span>
                  <button className="btn btn-small" disabled={busy} onClick={() => void run({ service: accSel, playlistId: p.id })}>{t("plImport.importThis")}</button>
                </li>
              ))}
            </ul>
          ) : <p className="small muted">{t("plImport.noPlaylists")}</p>)}
        </div>
        <div className="folder-actions">
          <input className="text-input" style={{ flex: 1 }} placeholder={t("plImport.urlPlaceholder")} value={url} onChange={(e) => setUrl(e.target.value)} onKeyDown={(e) => e.key === "Enter" && url.trim() && void run({ url })} aria-label={t("plImport.urlPlaceholder")} />
          <button className="btn btn-primary" disabled={busy || !url.trim()} onClick={() => void run({ url })}>{busy ? t("plImport.reading") : t("plImport.read")}</button>
          <button className="btn" disabled={busy} onClick={async () => { const p = await pickPlaylistFile(t("plImport.file")); if (p) void run({ path: p }); }}>
            <FileUp size={14} aria-hidden /> {t("plImport.file")}
          </button>
        </div>
        <details>
          <summary className="small">{t("plImport.pasteTitle")}</summary>
          <textarea className="text-input" rows={5} value={text} placeholder={t("plImport.pastePlaceholder")} onChange={(e) => setText(e.target.value)} />
          <button className="btn btn-small" disabled={busy || !text.trim()} onClick={() => void run({ text })}>{t("plImport.readText")}</button>
        </details>

        {res?.hint && (
          <div className="note-info">
            <p>{t(`plImport.hints.${res.hint}`)}</p>
            {res.hint === "youtube_no_key" && (
              <div className="folder-actions">
                <input className="text-input" type="password" placeholder={t("plImport.ytKey")} value={ytKey} onChange={(e) => setYtKey(e.target.value)} aria-label={t("plImport.ytKey")} />
                <button className="btn btn-small" disabled={!ytKey.trim()} onClick={async () => { if (inTauri) await invoke("youtube_key_set", { key: ytKey }); setYtKey(""); void run({ url }); }}>{t("plImport.ytKeySave")}</button>
              </div>
            )}
            <p className="small muted">{t("plImport.fallback")}</p>
          </div>
        )}

        {res && !res.hint && (
          <>
            <div className="row-between">
              <strong>{res.name} · {t("plImport.count", { count: items.length })}</strong>
              <span className="small">
                <span className="match-badge match-present">{count("present")}</span> <span className="match-badge match-other_version">{count("other_version")}</span>{" "}
                <span className="match-badge match-uncertain">{count("uncertain")}</span> <span className="match-badge match-missing">{count("missing")}</span>
              </span>
            </div>
            {res.reimport && (
              <p className="small">
                {t("plImport.since", { added: res.addedSince.length, removed: res.removedSince.length })}
                {res.addedSince.length > 0 && <span className="muted"> + {res.addedSince.slice(0, 5).join(" · ")}</span>}
                {res.removedSince.length > 0 && <span className="muted"> − {res.removedSince.slice(0, 5).join(" · ")}</span>}
              </p>
            )}
            <div className="pl-table">
              {items.map((i, k) => (
                <div key={k} className="pl-row">
                  <MatchBadge m={i.match} />
                  <span className="pl-wanted" title={i.raw}>{label(i)}</span>
                  <span className="pl-found muted small">{i.match.label ?? "—"}</span>
                  <button className="icon-btn" title={t("plImport.change")} aria-label={t("plImport.change")} onClick={() => { setFix(k); setFixSearch(`${i.artists[0] ?? ""} ${i.title}`); }}>
                    <Search size={14} aria-hidden />
                  </button>
                  {fix === k && (
                    <div className="pl-fix">
                      <input className="text-input" autoFocus value={fixSearch} onChange={(e) => setFixSearch(e.target.value)} aria-label={t("plImport.change")} />
                      {fixFound.map((r) => (
                        <button
                          key={r.id}
                          className="link-btn small"
                          onClick={() => {
                            const next = { ...res, items: res.items.map((x, j) => (j === k ? { ...x, match: { status: "present" as const, trackId: r.id, score: 100, label: `${r.mainArtist ?? ""} – ${r.title ?? r.fileName}${r.version ? ` (${r.version})` : ""}` } } : x)) };
                            setRes(next);
                            setFix(null);
                          }}
                        >
                          {r.mainArtist} – {r.title ?? r.fileName}
                          {r.version ? ` (${r.version})` : ""}
                        </button>
                      ))}
                      <button className="link-btn small" onClick={() => { setRes({ ...res, items: res.items.map((x, j) => (j === k ? { ...x, match: { status: "missing", trackId: null, score: 0, label: null } } : x)) }); setFix(null); }}>
                        {t("plImport.markMissing")}
                      </button>
                    </div>
                  )}
                </div>
              ))}
            </div>
            <div className="dialog-actions">
              <button className="btn" onClick={() => void report()}>{t("plImport.report")}</button>
              {followable(res.source) && !followedList.some((f) => f.source === res.source) && (
                <label className="check-row" title={t("plImport.followHint")}>
                  <input type="checkbox" checked={follow} onChange={(e) => setFollow(e.target.checked)} /> {t("plImport.follow")}
                </label>
              )}
              <button className="btn" disabled={!present.length} onClick={() => void toPlaylist()}>{t("plImport.createPlaylist", { count: present.length })}</button>
              <button className="btn btn-primary" disabled={!missing.length} onClick={() => void toWishlist()}>{t("plImport.toWishlist", { count: missing.length })}</button>
            </div>
          </>
        )}
        {!res && <p className="hint small">{t("plImport.intro")}</p>}
        {followedList.length > 0 && (
          <section className="pl-followed">
            <h3 className="form-label">{t("plImport.followedTitle")}</h3>
            <p className="hint small">{t("plImport.followHint")}</p>
            <ul>
              {followedList.map((f) => (
                <li key={f.source}>
                  <strong>{f.name}</strong>
                  {f.checkedAt > 0 && <span className="small muted"> · {t("plImport.checkedAt", { date: new Date(f.checkedAt * 1000).toLocaleString() })}</span>}{" "}
                  <button
                    className="link-btn"
                    onClick={() =>
                      void importFollow(f.source, f.name, null)
                        .then(importFollowed)
                        .then(setFollowedList)
                    }
                  >
                    {t("plImport.unfollow")}
                  </button>
                </li>
              ))}
            </ul>
          </section>
        )}
      </div>
    </Modal>
  );
}

/** Adresse de playlist reconnue (pour la proposer depuis la recherche). */
export function isPlaylistLink(s: string): boolean {
  return /deezer\.com\/(?:[a-z]{2}\/)?playlist\/\d+|(?:youtube\.com|youtu\.be)\/.*[?&]list=|open\.spotify\.com\/(?:intl-[a-z]+\/)?playlist\/|music\.apple\.com\/.*\/playlist\//.test(s.trim());
}
