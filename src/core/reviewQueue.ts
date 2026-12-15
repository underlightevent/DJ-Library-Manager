import type { ResultRow } from "./online";

/** Nombre de morceaux renvoyés au plus par le moteur (`online_results`). */
export const QUEUE_LIMIT = 500;

export interface Queue {
  rows: ResultRow[];
  /** Morceau affiché : retenu par son numéro, jamais par sa place dans la liste. */
  selected: number | null;
  /** Le morceau affiché a été gardé tel quel alors qu'il a changé : à relire quand on le quitte. */
  held: boolean;
}

export const EMPTY_QUEUE: Queue = { rows: [], selected: null, held: false };

/** Morceau traité (ici, ailleurs ou par l'application) ou supprimé : il peut quitter l'écran. */
function isDone(id: number, all: ResultRow[]): boolean {
  const r = all.find((x) => x.trackId === id);
  if (!r) return all.length < QUEUE_LIMIT;
  return r.status === "accepted" || r.status === "rejected" || r.status === "auto";
}

/** Nouvelle liste reçue du moteur pendant que l'utilisateur travaille :
 * - le morceau affiché reste affiché, sans changer, tant qu'il n'est pas traité ;
 * - l'ordre ne bouge pas : les nouveaux morceaux s'ajoutent à la fin ;
 * - une fois traité, on passe au suivant de la liste (au précédent s'il était le dernier). */
export function mergeQueue(prev: Queue, fresh: ResultRow[], all: ResultRow[]): Queue {
  const byId = new Map(fresh.map((r) => [r.trackId, r]));
  const rows: ResultRow[] = [];
  let held = false;
  for (const old of prev.rows) {
    const now = byId.get(old.trackId);
    byId.delete(old.trackId);
    if (old.trackId !== prev.selected) {
      if (now) rows.push(now);
    } else if (now || !isDone(old.trackId, all)) {
      held = !now || JSON.stringify(now) !== JSON.stringify(old);
      rows.push(old);
    }
  }
  rows.push(...byId.values());

  const kept = new Set(rows.map((r) => r.trackId));
  let selected = prev.selected;
  if (selected === null || !kept.has(selected)) {
    const at = prev.rows.findIndex((r) => r.trackId === prev.selected);
    const after = at < 0 ? [] : prev.rows.slice(at + 1);
    const before = at < 0 ? [] : prev.rows.slice(0, at).reverse();
    selected = [...after, ...before].find((r) => kept.has(r.trackId))?.trackId ?? rows[0]?.trackId ?? null;
  }
  return { rows, selected, held };
}
