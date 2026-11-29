import { useMemo, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { BookOpen, Search, X } from "lucide-react";
import guide from "../../docs/GUIDE_UTILISATEUR.md?raw";
import logo from "../assets/logo.png";

/** Une rubrique de la notice (titre de niveau 2 et son texte). */
interface Section {
  id: string;
  title: string;
  lines: string[];
}

/** Sans accents ni majuscules, pour une recherche tolérante. */
const fold = (s: string) => s.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();

/** Découpe le guide en rubriques ; les images et le sommaire manuel sont retirés. */
function sections(md: string): Section[] {
  const out: Section[] = [];
  let cur: Section | null = null;
  for (const raw of md.split(/\r?\n/)) {
    if (raw.startsWith("## ")) {
      const title = raw.slice(3).trim();
      cur = { id: `s${out.length}`, title, lines: [] };
      out.push(cur);
    } else if (cur && !raw.startsWith("![") && !raw.startsWith("**Sommaire")) {
      cur.lines.push(raw);
    }
  }
  return out;
}

/** Texte en ligne : **gras**, `code`, [liens](…) réduits à leur texte, mots recherchés surlignés. */
function inline(text: string, terms: string[]): ReactNode[] {
  const cleaned = text.replace(/\[([^\]]+)\]\([^)]*\)/g, "$1");
  const parts: ReactNode[] = [];
  const re = /(\*\*[^*]+\*\*|`[^`]+`)/g;
  let last = 0;
  let k = 0;
  const mark = (s: string): ReactNode[] => {
    if (terms.length === 0) return [s];
    const f = fold(s);
    const out: ReactNode[] = [];
    let i = 0;
    while (i < s.length) {
      let best = -1;
      let len = 0;
      for (const term of terms) {
        const j = f.indexOf(term, i);
        if (j >= 0 && (best < 0 || j < best)) {
          best = j;
          len = term.length;
        }
      }
      if (best < 0) {
        out.push(s.slice(i));
        break;
      }
      if (best > i) out.push(s.slice(i, best));
      out.push(<mark key={`m${k++}`}>{s.slice(best, best + len)}</mark>);
      i = best + len;
    }
    return out;
  };
  for (const m of cleaned.matchAll(re)) {
    if (m.index! > last) parts.push(...mark(cleaned.slice(last, m.index)));
    const tok = m[0];
    if (tok.startsWith("**")) parts.push(<strong key={`b${k++}`}>{mark(tok.slice(2, -2))}</strong>);
    else parts.push(<code key={`c${k++}`}>{tok.slice(1, -1)}</code>);
    last = m.index! + tok.length;
  }
  if (last < cleaned.length) parts.push(...mark(cleaned.slice(last)));
  return parts;
}

/** Texte d'une rubrique en blocs : sous-titres, paragraphes, listes, tableaux, encadrés. */
function Body({ lines, terms }: { lines: string[]; terms: string[] }) {
  const blocks: ReactNode[] = [];
  let i = 0;
  let k = 0;
  while (i < lines.length) {
    const l = lines[i];
    if (!l.trim()) {
      i++;
      continue;
    }
    if (l.startsWith("### ")) {
      blocks.push(<h3 key={k++}>{inline(l.slice(4), terms)}</h3>);
      i++;
    } else if (l.startsWith("|")) {
      const rows: string[][] = [];
      while (i < lines.length && lines[i].startsWith("|")) {
        const cells = lines[i].split("|").slice(1, -1).map((c) => c.trim());
        if (!cells.every((c) => /^-+$/.test(c))) rows.push(cells);
        i++;
      }
      blocks.push(
        <table key={k++} className="plain-table help-table">
          <tbody>
            {rows.map((r, ri) => (
              <tr key={ri}>{r.map((c, ci) => (ri === 0 ? <th key={ci}>{inline(c, terms)}</th> : <td key={ci}>{inline(c, terms)}</td>))}</tr>
            ))}
          </tbody>
        </table>,
      );
    } else if (/^\s*([-*]|\d+\.) /.test(l)) {
      const ordered = /^\s*\d+\. /.test(l);
      const items: string[] = [];
      while (i < lines.length && (/^\s*([-*]|\d+\.) /.test(lines[i]) || (/^\s{2,}\S/.test(lines[i]) && items.length))) {
        if (/^\s*([-*]|\d+\.) /.test(lines[i])) items.push(lines[i].replace(/^\s*([-*]|\d+\.) /, ""));
        else items[items.length - 1] += ` ${lines[i].trim()}`;
        i++;
      }
      const List = ordered ? "ol" : "ul";
      blocks.push(
        <List key={k++}>
          {items.map((it, j) => <li key={j}>{inline(it, terms)}</li>)}
        </List>,
      );
    } else if (l.startsWith(">")) {
      blocks.push(<p key={k++} className="note-info small">{inline(l.replace(/^>\s?/, ""), terms)}</p>);
      i++;
    } else {
      let text = l;
      i++;
      while (i < lines.length && lines[i].trim() && !/^(#|\||>|\s*([-*]|\d+\.) )/.test(lines[i])) {
        text += ` ${lines[i].trim()}`;
        i++;
      }
      blocks.push(<p key={k++}>{inline(text, terms)}</p>);
    }
  }
  return <>{blocks}</>;
}

/** Notice d'utilisation de toute l'application (le guide utilisateur), avec recherche. */
export function HelpView() {
  const { t } = useTranslation();
  const all = useMemo(() => sections(guide), []);
  const [q, setQ] = useState("");
  const main = useRef<HTMLDivElement>(null);
  const terms = useMemo(() => fold(q).split(/\s+/).filter((w) => w.length >= 2), [q]);
  // Rubriques qui contiennent tous les mots cherchés (titre ou texte).
  const shown = useMemo(
    () => (terms.length === 0 ? all : all.filter((s) => terms.every((w) => fold(`${s.title}\n${s.lines.join("\n")}`).includes(w)))),
    [all, terms],
  );
  const go = (id: string) => main.current?.querySelector(`#${id}`)?.scrollIntoView({ behavior: "smooth", block: "start" });

  return (
    <div className="help">
      <aside className="help-toc">
        <img className="help-logo" src={logo} alt={t("app.name")} />
        <h1><BookOpen size={20} aria-hidden /> {t("help.title")}</h1>
        <div className="help-search">
          <Search size={15} aria-hidden />
          <input
            autoFocus
            type="search"
            value={q}
            placeholder={t("help.search")}
            aria-label={t("help.search")}
            onChange={(e) => setQ(e.target.value)}
          />
          {q && (
            <button className="icon-btn" onClick={() => setQ("")} aria-label={t("help.clear")}>
              <X size={14} aria-hidden />
            </button>
          )}
        </div>
        <p className="muted small">{terms.length ? t("help.results", { count: shown.length }) : t("help.hint")}</p>
        <nav>
          {shown.map((s) => (
            <button key={s.id} className="help-toc-item" onClick={() => go(s.id)}>
              {s.title}
            </button>
          ))}
        </nav>
      </aside>
      <div className="help-main" ref={main}>
        {shown.length === 0 && <p className="muted">{t("help.none")}</p>}
        {shown.map((s) => (
          <section key={s.id} id={s.id} className="help-section">
            <h2>{inline(s.title, terms)}</h2>
            <Body lines={s.lines} terms={terms} />
          </section>
        ))}
      </div>
    </div>
  );
}
