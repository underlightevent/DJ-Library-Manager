import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Disc3, Library, Play } from "lucide-react";
import { CAMELOT_KEYS, camelotKey, compatible, SAFE, type CamelotKey, type Relation } from "../core/camelot";
import { emptyQuery, libraryFacets, libraryQuery, libraryRows, type TrackRow } from "../core/library";
import { toCamelot } from "../core/format";

const SIZE = 440;
const C = SIZE / 2;
const R_OUT = 212;
const R_MID = 146;
const R_IN = 80;

/** Point à la distance `r` du centre, à `deg` degrés depuis le haut (sens des aiguilles). */
function pt(r: number, deg: number): [number, number] {
  const a = ((deg - 90) * Math.PI) / 180;
  return [C + r * Math.cos(a), C + r * Math.sin(a)];
}

/** Part de couronne entre les rayons r1 et r2, centrée sur `deg`, large de 30°. */
function slice(r1: number, r2: number, deg: number): string {
  const [a, b] = [deg - 15, deg + 15];
  const [x1, y1] = pt(r2, a);
  const [x2, y2] = pt(r2, b);
  const [x3, y3] = pt(r1, b);
  const [x4, y4] = pt(r1, a);
  return `M${x1},${y1} A${r2},${r2} 0 0 1 ${x2},${y2} L${x3},${y3} A${r1},${r1} 0 0 0 ${x4},${y4} Z`;
}

/** 12 en haut, puis 1, 2, 3… dans le sens des aiguilles d'une montre. */
const angleOf = (num: number) => (num % 12) * 30;
/** Une couleur par numéro, plus claire pour les majeures. */
const colorOf = (k: CamelotKey) => `hsl(${((k.num - 1) * 30 + 150) % 360} 62% ${k.letter === "B" ? 72 : 60}%)`;

type Toast = (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;

/**
 * Roue de Camelot (0.9.39) : choisir une tonalité montre les tonalités compatibles pour un
 * enchaînement harmonique et les titres de la bibliothèque dans cette tonalité. Rien n'est
 * modifié : l'écran ne fait que lire la bibliothèque.
 */
export function CamelotView({ selection, onPlay, onShowInLibrary, onToast }: {
  selection: number[];
  onPlay: (id: number) => void;
  onShowInLibrary: (keys: string[]) => void;
  onToast: Toast;
}) {
  const { t } = useTranslation();
  const [sel, setSel] = useState<string | null>(null);
  const [bold, setBold] = useState(false);
  const [listMode, setListMode] = useState<"key" | "compatible">("key");
  const [counts, setCounts] = useState<Record<string, number>>({});
  const [rows, setRows] = useState<TrackRow[] | null>(null);
  const [total, setTotal] = useState(0);
  const [selKey, setSelKey] = useState<string | null>(null);

  // Nombre de titres par tonalité (pastilles de la roue).
  useEffect(() => {
    void libraryFacets(emptyQuery)
      .then((f) => setCounts(Object.fromEntries(f.keys.map((k) => [k.value.toUpperCase(), k.count]))))
      .catch(() => setCounts({}));
  }, []);
  // Tonalité du morceau sélectionné dans la bibliothèque (raccourci).
  useEffect(() => {
    if (!selection.length) return setSelKey(null);
    void libraryRows([selection[0]]).then((r) => {
      const code = toCamelot(r[0]?.key);
      setSelKey(camelotKey(code) ? code : null);
    });
  }, [selection]);

  const compat = useMemo(() => (sel ? compatible(sel) : []), [sel]);
  const shown = compat.filter((c) => bold || SAFE.includes(c.relation));
  const relationOf = (code: string): Relation | null => shown.find((c) => c.key.code === code)?.relation ?? null;
  const listKeys = useMemo(() => (sel ? (listMode === "key" ? [sel] : shown.map((c) => c.key.code)) : []), [sel, listMode, shown]);
  const listKeysId = listKeys.join(",");

  useEffect(() => {
    if (!listKeys.length) {
      setRows(null);
      return;
    }
    let alive = true;
    void (async () => {
      try {
        const ids = await libraryQuery({ ...emptyQuery, keys: listKeys });
        const r = await libraryRows(ids.slice(0, 500));
        if (!alive) return;
        // Navigateur (aperçu) : le filtre par tonalité n'y existe pas, il est refait ici.
        const wanted = new Set(listKeys);
        const kept = r.filter((x) => wanted.has(toCamelot(x.key)));
        kept.sort((a, b) => (a.bpm ?? 999) - (b.bpm ?? 999));
        setRows(kept);
        setTotal(kept.length < r.length ? kept.length : ids.length);
      } catch {
        if (alive) onToast(t("camelot.error"), undefined, "error");
      }
    })();
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [listKeysId]);

  const k = sel ? camelotKey(sel) : null;
  const cell = (key: CamelotKey, r1: number, r2: number) => {
    const deg = angleOf(key.num);
    const rel = relationOf(key.code);
    const dim = sel != null && rel == null;
    const [tx, ty] = pt((r1 + r2) / 2, deg);
    const n = counts[key.code] ?? 0;
    return (
      <g
        key={key.code}
        className={`cw-cell${sel === key.code ? " cw-selected" : ""}${rel && rel !== "same" ? ` cw-${SAFE.includes(rel) ? "safe" : "bold"}` : ""}${dim ? " cw-dim" : ""}`}
        role="button"
        tabIndex={0}
        aria-pressed={sel === key.code}
        aria-label={`${key.code}, ${key.en}, ${key.frLong}, ${t("camelot.tracks", { count: n })}`}
        onClick={() => setSel(sel === key.code ? null : key.code)}
        onKeyDown={(e) => (e.key === "Enter" || e.key === " ") && (e.preventDefault(), setSel(sel === key.code ? null : key.code))}
      >
        <title>{`${key.code} · ${key.en}${key.enAlt ? ` (${key.enAlt})` : ""} · ${key.frLong} — ${t("camelot.tracks", { count: n })}`}</title>
        <path d={slice(r1, r2, deg)} fill={colorOf(key)} />
        <text x={tx} y={ty - 13} className="cw-code">{key.code}</text>
        <text x={tx} y={ty + 2} className="cw-en">{key.en}</text>
        <text x={tx} y={ty + 15} className="cw-fr">{key.fr}</text>
      </g>
    );
  };

  return (
    <div className="tool-view camelot-view">
      <h1 className="tool-title"><Disc3 size={20} aria-hidden /> {t("nav.camelot")}</h1>
      <p className="hint">{t("camelot.intro")}</p>

      <div className="camelot-layout">
        <div className="camelot-wheel-box">
          <svg className="camelot-wheel" viewBox={`0 0 ${SIZE} ${SIZE}`} role="group" aria-label={t("nav.camelot")}>
            {/* Cases mises en avant dessinées en dernier : leur contour reste visible en entier. */}
            {CAMELOT_KEYS.map((x) => ({ x, p: sel === x.code ? 2 : relationOf(x.code) ? 1 : 0 }))
              .sort((a, b) => a.p - b.p)
              .map(({ x }) => (x.letter === "B" ? cell(x, R_MID, R_OUT) : cell(x, R_IN, R_MID)))}
            <circle cx={C} cy={C} r={R_IN - 4} className="cw-center" />
            {k ? (
              <>
                <text x={C} y={C - 14} className="cw-center-code">{k.code}</text>
                <text x={C} y={C + 8} className="cw-center-name">{k.en}</text>
                <text x={C} y={C + 26} className="cw-center-name">{k.frLong}</text>
              </>
            ) : (
              <text x={C} y={C + 4} className="cw-center-name">{t("camelot.pick")}</text>
            )}
          </svg>
          <div className="camelot-options">
            <span className="small muted">{t("camelot.ringsHint")}</span>
            {selKey && (
              <button className="btn btn-small" onClick={() => setSel(selKey)}>{t("camelot.fromSelection", { key: selKey })}</button>
            )}
          </div>
        </div>

        <div className="camelot-side">
          {!k && <p className="muted">{t("camelot.empty")}</p>}
          {k && (
            <>
              <h2 className="camelot-h">
                {k.code} · {k.en}{k.enAlt ? ` (${k.enAlt})` : ""} · {k.frLong}
                <span className="muted small"> — {t("camelot.tracks", { count: counts[k.code] ?? 0 })}</span>
              </h2>
              <label className="check-row">
                <input type="checkbox" checked={bold} onChange={(e) => setBold(e.target.checked)} /> {t("camelot.showBold")}
              </label>
              <ul className="camelot-compat">
                {shown.map(({ key, relation }) => (
                  <li key={key.code} className={`cw-rel-${SAFE.includes(relation) ? "safe" : "bold"}`}>
                    <button className="link-btn" onClick={() => setSel(key.code)} title={t("camelot.goTo")}>
                      <span className="cw-swatch" style={{ background: colorOf(key) }} aria-hidden />
                      <strong>{key.code}</strong> {key.en} · {key.fr}
                    </button>
                    <span className="small muted"> {t(`camelot.rel.${relation}`)}</span>
                    <span className="small tabular"> · {counts[key.code] ?? 0}</span>
                  </li>
                ))}
              </ul>
            </>
          )}
        </div>
      </div>

      {k && (
        <section className="camelot-list">
          <div className="row-between">
            <div className="seg" role="group" aria-label={t("camelot.listLabel")}>
              <button className="btn btn-small" aria-pressed={listMode === "key"} onClick={() => setListMode("key")}>{t("camelot.listKey", { key: k.code })}</button>
              <button className="btn btn-small" aria-pressed={listMode === "compatible"} onClick={() => setListMode("compatible")}>{t("camelot.listCompatible")}</button>
            </div>
            <button className="btn btn-small" onClick={() => onShowInLibrary(listKeys)}>
              <Library size={14} aria-hidden /> {t("camelot.openLibrary")}
            </button>
          </div>
          {rows == null ? (
            <p className="muted small">{t("camelot.loading")}</p>
          ) : rows.length === 0 ? (
            <p className="muted small">{t("camelot.none")}</p>
          ) : (
            <>
              {total > rows.length && <p className="small muted">{t("camelot.limited", { shown: rows.length, total })}</p>}
              <table className="camelot-table">
                <thead>
                  <tr>
                    <th aria-label={t("camelot.play")} />
                    <th>{t("camelot.colTrack")}</th>
                    <th>BPM</th>
                    <th>{t("camelot.colKey")}</th>
                    <th>{t("camelot.colGenre")}</th>
                  </tr>
                </thead>
                <tbody>
                  {rows.map((r) => {
                    const ck = camelotKey(toCamelot(r.key));
                    return (
                      <tr key={r.id} onDoubleClick={() => onPlay(r.id)}>
                        <td>
                          <button className="icon-btn" title={t("camelot.play")} aria-label={t("camelot.play")} onClick={() => onPlay(r.id)}>
                            <Play size={13} aria-hidden />
                          </button>
                        </td>
                        <td>
                          {r.mainArtist ?? r.artists.join(", ")} – {r.title ?? r.fileName}
                          {r.version ? <span className="muted"> ({r.version})</span> : null}
                        </td>
                        <td className="tabular">{r.bpm != null ? Math.round(r.bpm) : "—"}</td>
                        <td>
                          {ck ? (
                            <>
                              <span className="cw-swatch" style={{ background: colorOf(ck) }} aria-hidden /> {ck.code} · {ck.en} · {ck.fr}
                            </>
                          ) : (r.key ?? "—")}
                        </td>
                        <td className="muted">{r.genre ?? ""}</td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </>
          )}
        </section>
      )}
    </div>
  );
}
