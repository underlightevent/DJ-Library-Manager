import { describe, expect, it, vi } from "vitest";

let release: (() => void) | null = null;
vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn((cmd: string) =>
    cmd === "lent"
      ? new Promise((resolve) => {
          release = () => resolve("fini");
        })
      : Promise.reject(new Error("échec")),
  ),
}));

import { invoke, oldestPending, onPendingChange, pendingCount } from "./invoke";

describe("suivi des appels au moteur", () => {
  it("un appel en cours est visible jusqu'à sa fin", async () => {
    let changes = 0;
    const off = onPendingChange(() => changes++);
    expect(oldestPending()).toBeNull();
    const p = invoke<string>("lent");
    expect(pendingCount()).toBe(1);
    expect(oldestPending()?.cmd).toBe("lent");
    release!();
    await expect(p).resolves.toBe("fini");
    expect(pendingCount()).toBe(0);
    expect(oldestPending()).toBeNull();
    expect(changes).toBe(2);
    off();
  });

  it("un appel en échec ne reste pas affiché", async () => {
    await expect(invoke("autre")).rejects.toThrow("échec");
    expect(pendingCount()).toBe(0);
  });
});
