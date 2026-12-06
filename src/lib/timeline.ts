// Pure geometry and editing rules for the vertical day timeline.
import type { BlockKind } from "../bindings/BlockKind";
import type { Draft } from "../bindings/Draft";

export const PX_PER_MIN = 1.2;
export const SNAP = 5;
export const STEP = 15;
export const KINDS: BlockKind[] = ["deep", "shallow", "break", "admin", "commitment"];
export const KIND_LABEL: Record<BlockKind, string> = {
  deep: "Deep",
  shallow: "Shallow",
  break: "Break",
  admin: "Admin",
  commitment: "Commitment",
};

export interface Bounds {
  start: number;
  end: number;
}

export const snap = (min: number, step = SNAP) => Math.round(min / step) * step;

/** "09:05"; minutes past 24:00 wrap to the next morning. */
export function clockLabel(min: number): string {
  const m = ((Math.round(min) % 1440) + 1440) % 1440;
  return `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
}

/** Parse "9:05" or "09:05" into minutes, placed inside `bounds` (after midnight if needed). */
export function parseClock(text: string, bounds: Bounds): number | undefined {
  const match = /^(\d{1,2}):?(\d{2})$/.exec(text.trim());
  if (!match) return undefined;
  const [h, m] = [Number(match[1]), Number(match[2])];
  if (h > 24 || m > 59) return undefined;
  let min = h * 60 + m;
  if (min < bounds.start) min += 1440;
  return min <= bounds.end ? min : undefined;
}

export const duration = (b: Draft) => b.endMin - b.startMin;

/** The free interval around `at` given the other blocks. */
function room(others: Draft[], at: number, bounds: Bounds): Bounds {
  let start = bounds.start;
  let end = bounds.end;
  for (const o of others) {
    if (o.endMin <= at) start = Math.max(start, o.endMin);
    if (o.startMin >= at) end = Math.min(end, o.startMin);
  }
  return { start, end };
}

/** Move a block by `delta` minutes, stopping at neighbours and the day's edges. */
export function moveBlock(block: Draft, delta: number, others: Draft[], bounds: Bounds): Draft {
  const len = duration(block);
  const r = room(others, block.startMin, bounds);
  // Neighbours bound the move, so a block never jumps over another.
  const start = Math.min(Math.max(block.startMin + delta, r.start), r.end - len);
  if (start < r.start) return block;
  return { ...block, startMin: start, endMin: start + len };
}

/** Change a block's end, keeping at least `SNAP` minutes and stopping at the next block. */
export function resizeBlock(block: Draft, newEnd: number, others: Draft[], bounds: Bounds): Draft {
  const r = room(others, block.startMin, bounds);
  const end = Math.min(Math.max(newEnd, block.startMin + SNAP), r.end);
  return { ...block, endMin: end };
}

/** A block drawn from `a` to `b` (either order), clipped to free space around `a`. */
export function drawBlock(
  a: number,
  b: number,
  blocks: Draft[],
  bounds: Bounds,
): Draft | undefined {
  if (blocks.some((o) => o.startMin <= a && a < o.endMin)) return undefined;
  const r = room(blocks, a, bounds);
  const start = Math.max(Math.min(a, b), r.start);
  const end = Math.min(Math.max(a, b), r.end);
  if (end - start < SNAP) return undefined;
  return { kind: "deep", title: "", startMin: start, endMin: end };
}

/** First free slot of up to `length` minutes at or after `from`. */
export function nextGap(
  blocks: Draft[],
  from: number,
  length: number,
  bounds: Bounds,
): Draft | undefined {
  const sorted = [...blocks].sort((x, y) => x.startMin - y.startMin);
  let cursor = Math.max(from, bounds.start);
  for (const b of sorted) {
    if (b.endMin <= cursor) continue;
    if (b.startMin - cursor >= SNAP) break;
    cursor = Math.max(cursor, b.endMin);
  }
  const next = sorted.find((b) => b.startMin >= cursor);
  const end = Math.min(cursor + length, next?.startMin ?? bounds.end, bounds.end);
  if (end - cursor < SNAP) return undefined;
  return { kind: "deep", title: "", startMin: cursor, endMin: end };
}

export function cycleKind(kind: BlockKind): BlockKind {
  return KINDS[(KINDS.indexOf(kind) + 1) % KINDS.length] ?? "deep";
}

/** Minutes of each kind, for the day's summary. */
export function totals(blocks: Draft[]): Record<BlockKind, number> {
  const out: Record<BlockKind, number> = {
    deep: 0,
    shallow: 0,
    break: 0,
    admin: 0,
    commitment: 0,
  };
  for (const b of blocks) out[b.kind] += duration(b);
  return out;
}
