import { useEffect, useRef, useState } from "react";
import type { BlockKind } from "../../bindings/BlockKind";
import type { DayPlan } from "../../bindings/DayPlan";
import type { Draft } from "../../bindings/Draft";
import {
  PX_PER_MIN,
  blockers,
  clockLabel,
  drawBlock,
  duration,
  layout,
  moveBlock,
  resizeBlock,
  snap,
  type Bounds,
} from "../../lib/timeline";
import { blockRef } from "../../lib/usePlan";

export const KIND_CLASS: Record<BlockKind, string> = {
  deep: "bg-deep text-on-deep",
  shallow: "bg-shallow text-ink",
  break: "bg-rest text-ink",
  admin: "bg-admin text-ink",
  commitment: "kind-commitment text-ink",
};

type Drag =
  | { mode: "create"; anchor: number }
  | { mode: "move"; ref: string; origin: number; block: Draft }
  | { mode: "resize"; ref: string; block: Draft };

export function Timeline({
  plan,
  drafts,
  selected,
  onSelect,
  onCommit,
}: {
  plan: DayPlan;
  drafts: Draft[];
  selected: string | undefined;
  onSelect: (ref: string | undefined) => void;
  /** New full list of blocks; `created` is the ref of a block drawn just now. */
  onCommit: (blocks: Draft[], created?: string) => void;
}) {
  const bounds: Bounds = { start: plan.windowStart, end: plan.windowEnd };
  const height = (bounds.end - bounds.start) * PX_PER_MIN;
  const area = useRef<HTMLDivElement>(null);
  const [drag, setDrag] = useState<Drag>();
  const [preview, setPreview] = useState<Draft>();
  const locked = new Set(plan.blocks.filter((b) => b.locked).map((b) => b.id));
  const meta = new Map(plan.blocks.map((b) => [b.id, b]));

  // Bring the current time (or the morning) into view when a day opens.
  useEffect(() => {
    const scroller = area.current?.closest("main");
    const focus = plan.nowMin ?? Math.max(bounds.start, 8 * 60);
    scroller?.scrollTo({ top: Math.max(0, (focus - bounds.start - 90) * PX_PER_MIN) });
    // Only when the day changes, not on every edit.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [plan.date]);

  const minAt = (clientY: number) => {
    const top = area.current?.getBoundingClientRect().top ?? 0;
    return Math.min(
      bounds.end,
      Math.max(bounds.start, snap(bounds.start + (clientY - top) / PX_PER_MIN)),
    );
  };
  // The blocks a moved or resized block stops at: commitments may overlap anything (D29).
  const othersThan = (ref: string, block: Draft) =>
    blockers(
      drafts.filter((d) => blockRef(d) !== ref),
      block,
    );

  const onPointerDown = (e: React.PointerEvent) => {
    if (e.button !== 0) return;
    const target = e.target as HTMLElement;
    const blockEl = target.closest<HTMLElement>("[data-block]");
    const ref = blockEl?.dataset.block;
    const at = minAt(e.clientY);
    if (ref) {
      onSelect(ref);
      const block = drafts.find((d) => blockRef(d) === ref);
      if (!block || !plan.editable || locked.has(block.id ?? "")) return;
      const mode = target.closest("[data-handle]") ? "resize" : "move";
      setDrag(mode === "move" ? { mode, ref, origin: at, block } : { mode, ref, block });
    } else {
      onSelect(undefined);
      if (!plan.editable) return;
      setDrag({ mode: "create", anchor: at });
    }
    area.current?.setPointerCapture(e.pointerId);
  };

  const onPointerMove = (e: React.PointerEvent) => {
    if (!drag) return;
    const at = minAt(e.clientY);
    // A drawn block is deep: it stops at other blocks, not at commitments.
    if (drag.mode === "create")
      setPreview(drawBlock(drag.anchor, at, blockers(drafts, { kind: "deep" }), bounds));
    if (drag.mode === "move")
      setPreview(moveBlock(drag.block, at - drag.origin, othersThan(drag.ref, drag.block), bounds));
    if (drag.mode === "resize")
      setPreview(resizeBlock(drag.block, at, othersThan(drag.ref, drag.block), bounds));
  };

  const onPointerUp = () => {
    if (drag && preview) {
      if (drag.mode === "create") {
        const created = { ...preview, key: crypto.randomUUID() };
        onCommit([...drafts, created], blockRef(created));
      } else if (preview.startMin !== drag.block.startMin || preview.endMin !== drag.block.endMin) {
        onCommit(drafts.map((d) => (blockRef(d) === drag.ref ? preview : d)));
      }
    }
    setDrag(undefined);
    setPreview(undefined);
  };

  const y = (min: number) => (min - bounds.start) * PX_PER_MIN;
  const hours = [];
  for (let h = Math.ceil(bounds.start / 60); h * 60 <= bounds.end; h++) hours.push(h * 60);
  const shown = drafts
    .filter((d) => !(drag && drag.mode !== "create" && blockRef(d) === drag.ref && preview))
    .concat(preview && drag?.mode !== "create" ? [preview] : []);
  // Overlapping blocks (a commitment and what it overlaps) share the width side by side.
  const columns = layout(shown, blockRef);

  return (
    <div className="grid grid-cols-[3.5rem_1fr] select-none">
      <div className="relative" style={{ height }} aria-hidden>
        {hours.map((m) => (
          <span
            key={m}
            className="text-muted absolute right-3 -translate-y-1/2 text-xs"
            style={{ top: y(m) }}
          >
            {clockLabel(m)}
          </span>
        ))}
      </div>
      <div
        ref={area}
        data-testid="timeline"
        className={`border-rule relative border-l ${plan.editable ? "cursor-crosshair" : ""}`}
        style={{ height }}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={() => {
          setDrag(undefined);
          setPreview(undefined);
        }}
      >
        {hours.map((m) => (
          <div
            key={m}
            className="border-rule/70 absolute inset-x-0 border-t"
            style={{ top: y(m) }}
          />
        ))}
        {plan.replanFrom !== null && (
          <div
            className="bg-rule/35 absolute inset-x-0 top-0"
            style={{ height: y(plan.replanFrom) }}
            aria-hidden
          />
        )}
        {shown.map((d) => {
          const ref = blockRef(d);
          const info = d.id ? meta.get(d.id) : undefined;
          const isLocked = info?.locked ?? false;
          const isSelected = ref === selected;
          const h = duration(d) * PX_PER_MIN;
          const sessions = info?.sessions ?? [];
          const { col, cols } = columns.get(ref) ?? { col: 0, cols: 1 };
          const logged = sessions.reduce((sum, s) => sum + (s.loggedMinutes ?? 0), 0);
          return (
            <div
              key={ref}
              data-block={ref}
              data-kind={d.kind}
              data-recurring={d.recurringId ? "" : undefined}
              data-event={d.eventId ? "" : undefined}
              aria-selected={isSelected}
              className={`absolute overflow-hidden rounded-md px-2.5 transition-[box-shadow,filter,opacity] duration-150 hover:brightness-[1.04] ${KIND_CLASS[d.kind]} ${isLocked ? "opacity-60" : "cursor-grab"} ${isSelected ? "ring-ink ring-offset-paper ring-2 ring-offset-2" : ""}`}
              style={{
                top: y(d.startMin) + 1,
                height: h - 2,
                // Inset 0.5rem each side, as one column; columns 4px apart.
                left: `calc(0.5rem + (100% - 1rem) * ${col / cols})`,
                width: `calc((100% - 1rem) / ${cols} - ${cols > 1 ? 4 : 0}px)`,
              }}
            >
              <div
                className={`flex gap-x-2 ${h < 50 ? "items-center py-1 text-sm" : "flex-col py-1.5"}`}
              >
                <span className="min-w-0 truncate font-medium">
                  {d.recurringId && (
                    <span title="Repeats weekly" aria-label="Repeats weekly" className="mr-1.5">
                      ↻
                    </span>
                  )}
                  {d.eventId && (
                    <span
                      title="From your timetable"
                      aria-label="From your timetable"
                      className="mr-1.5"
                    >
                      ▦
                    </span>
                  )}
                  {d.title || "Untitled"}
                </span>
                <span className="shrink-0 text-sm opacity-80">
                  {clockLabel(d.startMin)}–{clockLabel(d.endMin)}
                  {sessions.some((s) => s.status === "running" || s.status === "paused")
                    ? " · in session"
                    : logged > 0
                      ? ` · ${logged} min logged`
                      : ""}
                </span>
              </div>
              {plan.editable && !isLocked && (
                <div data-handle className="absolute inset-x-0 bottom-0 h-2 cursor-ns-resize" />
              )}
            </div>
          );
        })}
        {preview && drag?.mode === "create" && (
          <div
            className="border-deep bg-wash/80 absolute right-2 left-2 rounded-md border-2 border-dashed px-2.5 py-1 text-sm"
            style={{ top: y(preview.startMin), height: duration(preview) * PX_PER_MIN }}
          >
            {clockLabel(preview.startMin)}–{clockLabel(preview.endMin)}
          </div>
        )}
        {plan.nowMin !== null && plan.nowMin >= bounds.start && plan.nowMin <= bounds.end && (
          <div
            className="pointer-events-none absolute inset-x-0 z-10 border-t-2 border-alert"
            style={{ top: y(plan.nowMin) }}
            data-testid="now-line"
          >
            <span className="bg-alert absolute -top-[5px] -left-[5px] size-2 rounded-full" />
          </div>
        )}
      </div>
    </div>
  );
}
