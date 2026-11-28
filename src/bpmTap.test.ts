import { describe, expect, it } from "vitest";
import { bpmFromTaps } from "./components/BpmTapDialog";

describe("outil BPM", () => {
  it("calcule le tempo à partir des taps", () => {
    expect(bpmFromTaps([0])).toBeNull();
    // Un tap toutes les 468,75 ms = 128 BPM.
    const taps = Array.from({ length: 9 }, (_, i) => 1000 + i * 468.75);
    expect(bpmFromTaps(taps)).toBeCloseTo(128, 5);
    // Moyenne glissante : seuls les 16 derniers intervalles comptent.
    const slow = Array.from({ length: 10 }, (_, i) => i * 1000);
    const fast = Array.from({ length: 17 }, (_, i) => 20_000 + i * 500);
    expect(bpmFromTaps([...slow, ...fast])).toBeCloseTo(120, 5);
  });
});
