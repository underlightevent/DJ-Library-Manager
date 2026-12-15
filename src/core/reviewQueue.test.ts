import { describe, expect, it } from "vitest";
import type { ResultRow } from "./online";
import { EMPTY_QUEUE, mergeQueue, type Queue } from "./reviewQueue";

const row = (trackId: number, status: ResultRow["status"] = "review", score = 70): ResultRow => ({
  trackId, status, score, candidates: [], applied: [], detail: null,
  current: { title: `Morceau ${trackId}`, artists: [], rating: 0 } as unknown as ResultRow["current"],
  fileName: `${trackId}.aiff`, durationMs: null, coverCount: 0, releaseGroup: null,
});
const ids = (q: Queue) => q.rows.map((r) => r.trackId);
const start = (selected: number): Queue => ({ rows: [row(1), row(2), row(3)], selected, held: false });

describe("file « À valider »", () => {
  it("affiche le premier morceau à l'ouverture", () => {
    expect(mergeQueue(EMPTY_QUEUE, [row(5), row(6)], []).selected).toBe(5);
    expect(mergeQueue(EMPTY_QUEUE, [], []).selected).toBeNull();
  });
  it("garde le morceau affiché et l'ordre quand d'autres arrivent en tête", () => {
    const fresh = [row(9), row(8), row(1), row(2), row(3)];
    const q = mergeQueue(start(1), fresh, fresh);
    expect(q.selected).toBe(1);
    expect(ids(q)).toEqual([1, 2, 3, 9, 8]);
  });
  it("garde le morceau affiché tel quel s'il est réanalysé", () => {
    const s = start(2);
    const gone = mergeQueue(s, [row(1), row(3)], [row(1), row(2, "pending"), row(3)]);
    expect(gone.selected).toBe(2);
    expect(gone.rows[1]).toBe(s.rows[1]);
    expect(gone.held).toBe(true);
    const changed = mergeQueue(s, [row(2, "review", 88), row(1), row(3)], []);
    expect(changed.rows[1]).toBe(s.rows[1]);
    expect(changed.held).toBe(true);
    expect(mergeQueue(s, [row(1), row(2), row(3)], []).held).toBe(false);
  });
  it("passe au suivant une fois le morceau traité, même si d'autres arrivent", () => {
    const all = [row(2, "accepted"), row(9), row(1), row(3)];
    const q = mergeQueue(start(2), [row(9), row(1), row(3)], all);
    expect(q.selected).toBe(3);
    expect(ids(q)).toEqual([1, 3, 9]);
    expect(mergeQueue(start(3), [row(1), row(2)], [row(3, "rejected"), row(1), row(2)]).selected).toBe(2);
  });
  it("quitte un morceau supprimé de la bibliothèque", () => {
    expect(mergeQueue(start(1), [row(2), row(3)], [row(2), row(3)]).selected).toBe(2);
  });
});
