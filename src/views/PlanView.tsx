import { useEffect, useRef, useState } from "react";
import type { Draft } from "../bindings/Draft";
import { ErrorNote } from "../components/Page";
import { BlockPanel, DaySummary } from "../components/plan/BlockPanel";
import { Timeline } from "../components/plan/Timeline";
import { api } from "../lib/api";
import { errorMessage } from "../lib/errors";
import { isTyping } from "../lib/nav";
import { parseDate } from "../lib/scoreboard";
import {
  STEP,
  blockers,
  clockLabel,
  cycleKind,
  moveBlock,
  nextGap,
  resizeBlock,
} from "../lib/timeline";
import { blockRef, usePlan } from "../lib/usePlan";
import { addDays } from "../lib/recurring";
import { useChanged } from "../lib/useChanged";
import { useQuery } from "../lib/useQuery";

const WEEKDAY = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTH = [
  "January",
  "February",
  "March",
  "April",
  "May",
  "June",
  "July",
  "August",
  "September",
  "October",
  "November",
  "December",
];

function longDate(iso: string) {
  const { d, m, weekday } = parseDate(iso);
  return `${WEEKDAY[weekday]} ${d} ${MONTH[m - 1]}`;
}

function shiftDate(iso: string, days: number) {
  const { y, m, d } = parseDate(iso);
  return new Date(Date.UTC(y, m - 1, d + days)).toISOString().slice(0, 10);
}

export function PlanView({
  hasOpenSession,
  onSessionStarted,
  onOpenTimetable,
  initialDate,
}: {
  hasOpenSession: boolean;
  onSessionStarted: () => void;
  /** Opens Settings at the timetable import. */
  onOpenTimetable: () => void;
  initialDate?: string;
}) {
  const [date, setDate] = useState<string | undefined>(initialDate);
  const [revision, setRevision] = useState<number>();
  const { plan, drafts, error, setError, commit, saved } = usePlan(date, revision);
  const rules = useQuery(api.recurringList);
  useChanged(["plan"], rules.reload);
  const [selected, setSelected] = useState<string>();
  const titleRef = useRef<HTMLInputElement>(null);
  const [focusTitle, setFocusTitle] = useState(0);

  useEffect(() => {
    if (focusTitle) titleRef.current?.focus();
  }, [focusTitle]);

  // A new block is selected by its client key until the backend gives it an id.
  if (selected && !drafts.some((d) => blockRef(d) === selected)) {
    const saved = drafts.find((d) => d.key === selected && d.id);
    if (saved) setSelected(blockRef(saved));
  }
  const sel = drafts.find((d) => blockRef(d) === selected);
  const info = sel?.id ? plan?.blocks.find((b) => b.id === sel.id) : undefined;
  const isToday = plan && plan.date === plan.today;
  const canStart = Boolean(
    plan?.editable &&
    isToday &&
    sel?.id &&
    sel.kind === "deep" &&
    !hasOpenSession &&
    plan.nowMin !== null &&
    sel.endMin > plan.nowMin,
  );

  const goTo = (next: string | undefined) => {
    setDate(next);
    setRevision(undefined);
    setSelected(undefined);
  };
  const replace = (next: Draft) => commit(drafts.map((d) => (blockRef(d) === selected ? next : d)));
  const others = () => drafts.filter((d) => blockRef(d) !== selected);
  const bounds = plan && { start: plan.windowStart, end: plan.windowEnd };

  const run = (p: Promise<unknown>) => p.catch((e: unknown) => setError(errorMessage(e)));
  const start = () => sel?.id && run(api.startBlock(sel.id).then(onSessionStarted));
  const replan = () => run(api.replan().then(() => setRevision(undefined)));
  const remove = () => {
    commit(others());
    setSelected(undefined);
  };
  const rule = rules.data?.find((r) => r.id === sel?.recurringId);
  const removeLater = () => {
    if (!plan || !rule) return;
    setSelected(undefined);
    void run(saved().then(() => api.recurringStop(rule.id, plan.date)));
  };
  const addBlock = () => {
    if (!plan || !bounds) return;
    const from = sel?.endMin ?? plan.nowMin ?? Math.max(bounds.start, 9 * 60);
    const gap = nextGap(drafts, Math.ceil(from / STEP) * STEP, 60, bounds);
    if (!gap) return setError("There is no free time left after that point.");
    const block = { ...gap, key: crypto.randomUUID() };
    commit([...drafts, block]);
    setSelected(blockRef(block));
    setFocusTitle((n) => n + 1);
  };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!plan || !bounds || isTyping(e.target) || e.ctrlKey || e.metaKey) return;
      const sorted = [...drafts].sort((a, b) => a.startMin - b.startMin);
      const index = sorted.findIndex((d) => blockRef(d) === selected);
      const editable = plan.editable && sel && !(info?.locked ?? false);
      const k = e.key;
      if ((k === "ArrowDown" || k === "ArrowUp") && (e.shiftKey || e.altKey)) {
        if (!editable) return;
        const delta = k === "ArrowDown" ? STEP : -STEP;
        replace(
          e.shiftKey
            ? moveBlock(sel, delta, blockers(others(), sel), bounds)
            : resizeBlock(sel, sel.endMin + delta, blockers(others(), sel), bounds),
        );
      } else if (k === "j" || k === "ArrowDown") {
        const next = sorted[Math.min(sorted.length - 1, index + 1)];
        if (next) setSelected(blockRef(next));
      } else if (k === "k" || k === "ArrowUp") {
        const prev = sorted[Math.max(0, index - 1)];
        if (prev) setSelected(blockRef(prev));
      } else if (k === "n" && plan.editable) addBlock();
      else if (k === "Enter" && sel) setFocusTitle((n) => n + 1);
      else if (k === "t" && editable) replace({ ...sel, kind: cycleKind(sel.kind) });
      else if ((k === "Delete" || k === "Backspace") && editable) remove();
      else if (k === "s" && canStart) start();
      else if (k === "r" && plan.canReplan) replan();
      else if (k === "[") goTo(shiftDate(plan.date, -1));
      else if (k === "]") goTo(shiftDate(plan.date, 1));
      else if (k === ".") goTo(undefined);
      else if (k === "Escape") setSelected(undefined);
      else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  if (!plan) return <ErrorNote message={error} />;
  const latest = plan.revisions.length;

  return (
    <div className="grid min-h-full grid-cols-[1fr_17rem]">
      <section className="px-8 pt-8 pb-16">
        <header className="bg-paper sticky top-0 z-20 -mx-8 mb-4 px-8 pt-1 pb-4">
          <div className="flex items-baseline justify-between gap-4">
            <h1 data-testid="plan-date">
              {longDate(plan.date)}
              {isToday && <span className="text-muted"> · today</span>}
            </h1>
            <div className="flex gap-1.5">
              <button
                type="button"
                className="btn px-2.5 py-1"
                onClick={() => goTo(shiftDate(plan.date, -1))}
                aria-label="Previous day"
              >
                ←
              </button>
              {!isToday && (
                <button type="button" className="btn px-2.5 py-1" onClick={() => goTo(undefined)}>
                  Today
                </button>
              )}
              <button
                type="button"
                className="btn px-2.5 py-1"
                onClick={() => goTo(shiftDate(plan.date, 1))}
                aria-label="Next day"
              >
                →
              </button>
            </div>
          </div>
          <div className="mt-3 flex flex-wrap items-center gap-2 text-sm">
            {latest > 1 && (
              <div role="group" aria-label="Revisions" className="flex items-center gap-1">
                <span className="text-muted mr-1">Revisions</span>
                {plan.revisions.map((r) => (
                  <button
                    key={r.id}
                    type="button"
                    aria-pressed={r.number === plan.revisionNumber}
                    className="btn aria-pressed:border-deep aria-pressed:bg-wash px-2 py-0.5"
                    onClick={() => {
                      setRevision(r.number === latest ? undefined : r.number);
                      setSelected(undefined);
                    }}
                  >
                    {r.number}
                  </button>
                ))}
              </div>
            )}
            {plan.replanFrom !== null && (
              <span className="text-muted">Re-planned at {clockLabel(plan.replanFrom)}</span>
            )}
            {plan.revisionNumber < latest && (
              <span className="text-muted">Showing an earlier version, read-only.</span>
            )}
            {plan.canReplan && (
              <button type="button" className="btn ml-auto px-2.5 py-1" onClick={replan}>
                Re-plan from now <kbd>R</kbd>
              </button>
            )}
          </div>
          <ErrorNote message={error} />
        </header>
        {drafts.length === 0 && plan.editable && (
          <p className="text-muted mb-4">
            No blocks yet. Drag on the timeline or press <kbd>N</kbd> to plan every minute of{" "}
            {isToday ? "today" : "this day"}.
          </p>
        )}
        <Timeline
          plan={plan}
          drafts={drafts}
          selected={selected}
          onSelect={setSelected}
          onCommit={(blocks, created) => {
            commit(blocks);
            if (created) {
              setSelected(created);
              setFocusTitle((n) => n + 1);
            }
          }}
        />
      </section>
      <aside className="border-rule sticky top-0 h-screen overflow-y-auto border-l px-5 py-9">
        {sel ? (
          <BlockPanel
            key={sel.key ?? blockRef(sel)}
            plan={plan}
            block={sel}
            info={info}
            rule={rule}
            canStart={canStart}
            titleRef={titleRef}
            onChange={replace}
            onDelete={remove}
            onDeleteLater={removeLater}
            onStart={start}
            beforeSave={saved}
          />
        ) : (
          <DaySummary
            plan={plan}
            drafts={drafts}
            rules={rules.data ?? []}
            onStopRule={(r) => void run(api.recurringStop(r.id, addDays(plan.today, 1)))}
            onOpenTimetable={onOpenTimetable}
          />
        )}
      </aside>
    </div>
  );
}
