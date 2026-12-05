import { describe, expect, it } from "vitest";
import type { OpenSession } from "../bindings/OpenSession";
import { formatClock, formatMinutes, liveFocusedMs, remainingMs } from "./session";

const open = (status: "running" | "paused", focusedMs: number): OpenSession =>
  ({
    session: { status, plannedMinutes: 50 },
    focusedMs,
    asOf: 1_000,
    distractionCount: 0,
  }) as unknown as OpenSession;

describe("session timing", () => {
  it("extrapolates only while running", () => {
    expect(liveFocusedMs(open("running", 60_000), 11_000)).toBe(70_000);
    expect(liveFocusedMs(open("paused", 60_000), 11_000)).toBe(60_000);
    expect(liveFocusedMs(open("running", 60_000), 0)).toBe(60_000);
  });

  it("counts down then into overtime", () => {
    expect(remainingMs(open("running", 0), 1_000)).toBe(50 * 60_000);
    expect(remainingMs(open("paused", 51 * 60_000), 1_000)).toBe(-60_000);
  });
});

describe("formatting", () => {
  it("formats clocks", () => {
    expect(formatClock(50 * 60_000)).toBe("50:00");
    expect(formatClock(1)).toBe("00:01");
    expect(formatClock(0)).toBe("00:00");
    expect(formatClock(-65_000)).toBe("+01:05");
    expect(formatClock(90 * 60_000)).toBe("1:30:00");
  });

  it("formats minutes", () => {
    expect(formatMinutes(0)).toBe("0 min");
    expect(formatMinutes(40)).toBe("40 min");
    expect(formatMinutes(120)).toBe("2 h");
    expect(formatMinutes(85)).toBe("1 h 25 min");
  });
});
