import { describe, expect, it } from "vitest";
import { busiestHours, targetHours } from "./review";

describe("review helpers", () => {
  it("ranks the busiest hours", () => {
    const byHour = Array.from({ length: 24 }, () => 0);
    byHour[9] = 2;
    byHour[14] = 5;
    byHour[11] = 2;
    expect(busiestHours(byHour)).toEqual([
      { hour: "14:00", count: 5 },
      { hour: "09:00", count: 2 },
      { hour: "11:00", count: 2 },
    ]);
    expect(busiestHours(Array.from({ length: 24 }, () => 0))).toEqual([]);
  });

  it("rounds targets to half hours", () => {
    expect(targetHours(600)).toBe(10);
    expect(targetHours(620)).toBe(10.5);
  });
});
