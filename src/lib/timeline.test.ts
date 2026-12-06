import { describe, expect, it } from "vitest";
import type { Draft } from "../bindings/Draft";
import {
  clockLabel,
  cycleKind,
  drawBlock,
  moveBlock,
  nextGap,
  parseClock,
  resizeBlock,
  totals,
} from "./timeline";

const B = { start: 240, end: 1680 };
const blk = (startMin: number, endMin: number, kind: Draft["kind"] = "deep"): Draft => ({
  kind,
  title: "",
  startMin,
  endMin,
});

describe("clock", () => {
  it("labels and parses, including after midnight", () => {
    expect(clockLabel(545)).toBe("09:05");
    expect(clockLabel(1530)).toBe("01:30");
    expect(parseClock("9:05", B)).toBe(545);
    expect(parseClock("0130", B)).toBe(1530);
    expect(parseClock("04:30", B)).toBe(270);
    expect(parseClock("05:00", B)).toBe(300);
    expect(parseClock("25:00", B)).toBeUndefined();
    expect(parseClock("noon", B)).toBeUndefined();
  });
});

describe("editing rules", () => {
  const others = [blk(540, 600), blk(720, 780)];

  it("moves within the gap without crossing neighbours", () => {
    const b = blk(630, 660);
    expect(moveBlock(b, 15, others, B)).toMatchObject({ startMin: 645, endMin: 675 });
    expect(moveBlock(b, 200, others, B)).toMatchObject({ startMin: 690, endMin: 720 });
    expect(moveBlock(b, -200, others, B)).toMatchObject({ startMin: 600, endMin: 630 });
    expect(moveBlock(blk(250, 300), -60, [], B)).toMatchObject({ startMin: 240 });
  });

  it("resizes up to the next block, never below the minimum", () => {
    const b = blk(630, 660);
    expect(resizeBlock(b, 700, others, B).endMin).toBe(700);
    expect(resizeBlock(b, 900, others, B).endMin).toBe(720);
    expect(resizeBlock(b, 600, others, B).endMin).toBe(635);
  });

  it("draws in either direction, clipped to the free space", () => {
    expect(drawBlock(630, 610, others, B)).toMatchObject({ startMin: 610, endMin: 630 });
    expect(drawBlock(630, 900, others, B)).toMatchObject({ startMin: 630, endMin: 720 });
    expect(drawBlock(550, 580, others, B)).toBeUndefined();
    expect(drawBlock(630, 632, others, B)).toBeUndefined();
  });

  it("finds the next gap", () => {
    expect(nextGap(others, 540, 60, B)).toMatchObject({ startMin: 600, endMin: 660 });
    expect(nextGap(others, 600, 180, B)).toMatchObject({ startMin: 600, endMin: 720 });
    expect(nextGap([blk(240, 1680)], 300, 60, B)).toBeUndefined();
    expect(nextGap([], 1670, 60, B)).toMatchObject({ startMin: 1670, endMin: 1680 });
  });

  it("cycles kinds and totals them", () => {
    expect(cycleKind("deep")).toBe("shallow");
    expect(cycleKind("admin")).toBe("commitment");
    expect(cycleKind("commitment")).toBe("deep");
    expect(totals([blk(0, 60), blk(60, 90, "break")])).toEqual({
      deep: 60,
      shallow: 0,
      break: 30,
      admin: 0,
      commitment: 0,
    });
  });
});
