import { useState } from "react";
import type { DayPlan } from "../../bindings/DayPlan";
import type { Draft } from "../../bindings/Draft";
import type { PlanBlock } from "../../bindings/PlanBlock";
import type { Recurring } from "../../bindings/Recurring";
import { describeRule } from "../../lib/recurring";
import { formatMinutes } from "../../lib/session";
import { KINDS, KIND_LABEL, clockLabel, duration, parseClock, totals } from "../../lib/timeline";
import { RepeatSection } from "./RepeatSection";

export function BlockPanel({
  plan,
  block,
  info,
  rule,
  canStart,
  onChange,
  onDelete,
  onDeleteLater,
  onStart,
  beforeSave,
  titleRef,
}: {
  plan: DayPlan;
  block: Draft;
  info: PlanBlock | undefined;
  /** The weekly rule this block came from. */
  rule: Recurring | undefined;
  canStart: boolean;
  onChange: (next: Draft) => void;
  onDelete: () => void;
  /** Delete this block and stop its rule from this day on. */
  onDeleteLater: () => void;
  onStart: () => void;
  beforeSave: () => Promise<void>;
  titleRef: React.RefObject<HTMLInputElement | null>;
}) {
  const locked = !plan.editable || (info?.locked ?? false);
  const bounds = { start: plan.windowStart, end: plan.windowEnd };
  const [title, setTitle] = useState(block.title);

  return (
    <div className="grid gap-4" aria-label="Selected block">
      <label className="grid gap-1.5">
        <span className="text-muted text-sm">Block</span>
        <input
          ref={titleRef}
          name="blockTitle"
          className="field"
          placeholder="What is this block for?"
          value={title}
          disabled={locked}
          onChange={(e) => setTitle(e.target.value)}
          onBlur={() => title !== block.title && onChange({ ...block, title })}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              if (title !== block.title) onChange({ ...block, title });
              e.currentTarget.blur();
            }
          }}
        />
      </label>
      <div className="flex flex-wrap gap-1.5" role="group" aria-label="Kind">
        {KINDS.map((k) => (
          <button
            key={k}
            type="button"
            disabled={locked}
            aria-pressed={block.kind === k}
            className="btn aria-pressed:border-deep aria-pressed:bg-wash px-2.5 py-1 text-sm"
            onClick={() => onChange({ ...block, kind: k })}
          >
            {KIND_LABEL[k]}
          </button>
        ))}
      </div>
      <div className="grid grid-cols-2 gap-3">
        <TimeField
          label="Starts"
          name="blockStart"
          value={block.startMin}
          disabled={locked}
          onCommit={(text) => {
            const m = parseClock(text, bounds);
            if (m !== undefined && m < block.endMin) onChange({ ...block, startMin: m });
          }}
        />
        <TimeField
          label="Ends"
          name="blockEnd"
          value={block.endMin}
          disabled={locked}
          onCommit={(text) => {
            const m = parseClock(text, bounds);
            if (m !== undefined && m > block.startMin) onChange({ ...block, endMin: m });
          }}
        />
      </div>
      <p className="text-muted text-sm">{formatMinutes(duration(block))}</p>
      {info && info.sessions.length > 0 && (
        <p className="text-sm">
          {info.sessions.length} session{info.sessions.length > 1 ? "s" : ""},{" "}
          {formatMinutes(info.sessions.reduce((s, x) => s + (x.loggedMinutes ?? 0), 0))} logged
        </p>
      )}
      {block.eventId && (
        <p className="text-muted text-sm" data-testid="from-timetable">
          From your imported timetable. Updating the timetable moves this block, unless you change
          it here.
        </p>
      )}
      {!locked && !block.eventId && (
        <RepeatSection
          key={`${block.id ?? ""}${rule?.id ?? ""}`}
          date={plan.date}
          block={block}
          rule={rule}
          beforeSave={beforeSave}
        />
      )}
      {locked ? (
        <p className="text-muted text-sm">
          {plan.editable
            ? "Before the re-plan point, so it stays as planned."
            : "This plan is read-only."}
        </p>
      ) : (
        <div className="flex flex-wrap gap-2">
          {canStart && (
            <button type="button" className="btn btn-primary" onClick={onStart}>
              Start session <kbd>S</kbd>
            </button>
          )}
          <button type="button" className="btn btn-danger" onClick={onDelete}>
            {rule ? "Delete this day" : "Delete"} <kbd>Del</kbd>
          </button>
          {rule && (
            <button type="button" className="btn btn-danger" onClick={onDeleteLater}>
              Delete this and later
            </button>
          )}
        </div>
      )}
    </div>
  );
}

function TimeField({
  label,
  name,
  value,
  disabled,
  onCommit,
}: {
  label: string;
  name: string;
  value: number;
  disabled: boolean;
  onCommit: (text: string) => void;
}) {
  const [text, setText] = useState(clockLabel(value));
  const [seen, setSeen] = useState(value);
  if (seen !== value) {
    setSeen(value);
    setText(clockLabel(value));
  }
  return (
    <label className="grid gap-1.5 text-sm">
      {label}
      <input
        name={name}
        className="field"
        value={text}
        disabled={disabled}
        onChange={(e) => setText(e.target.value)}
        onBlur={() => onCommit(text)}
        onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
      />
    </label>
  );
}

export function DaySummary({
  plan,
  drafts,
  rules,
  onStopRule,
  onOpenTimetable,
}: {
  plan: DayPlan;
  drafts: Draft[];
  rules: Recurring[];
  onStopRule: (rule: Recurring) => void;
  onOpenTimetable: () => void;
}) {
  const t = totals(drafts);
  // Still repeating from today on.
  const active = rules.filter((r) => !r.endsOn || r.endsOn >= plan.today);
  return (
    <div className="grid gap-5">
      <dl className="grid grid-cols-2 gap-y-2 text-sm">
        {KINDS.map((k) => (
          <div key={k} className="contents">
            <dt className="text-muted">{KIND_LABEL[k]}</dt>
            <dd data-testid={`total-${k}`}>{formatMinutes(t[k])}</dd>
          </div>
        ))}
        <dt className="text-muted">Re-plans today</dt>
        <dd data-testid="replans-day">{plan.replansDay}</dd>
        <dt className="text-muted">This week</dt>
        <dd data-testid="replans-week">{plan.replansWeek}</dd>
      </dl>
      {active.length > 0 && (
        <section aria-label="Repeating blocks" className="grid gap-2 text-sm">
          <h2 className="text-sm">Repeating</h2>
          <ul className="grid gap-2.5">
            {active.map((r) => (
              <li key={r.id} className="grid gap-0.5" data-testid="rule">
                <span className="flex items-baseline justify-between gap-2">
                  <span className="min-w-0 truncate">
                    {r.title || KIND_LABEL[r.kind]}{" "}
                    <span className="text-muted">
                      {clockLabel(r.startMin)}–{clockLabel(r.endMin)}
                    </span>
                  </span>
                  <button
                    type="button"
                    title="Stop after today: upcoming copies you haven't changed go"
                    className="text-muted shrink-0 cursor-pointer hover:underline"
                    onClick={() => onStopRule(r)}
                  >
                    Stop
                  </button>
                </span>
                <span className="text-muted">{describeRule(r)}</span>
              </li>
            ))}
          </ul>
        </section>
      )}
      <div className="text-muted grid gap-1.5 text-sm">
        <p>
          Drag on the timeline to add a block. Drag a block to move it, its bottom edge to resize
          it.
        </p>
        <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1">
          {[
            ["N", "New block"],
            ["J K", "Next, previous"],
            ["Shift ↑↓", "Move 15 min"],
            ["Alt ↑↓", "Resize 15 min"],
            ["T", "Change kind"],
            ["Enter", "Rename"],
            ["S", "Start session"],
            ["R", "Re-plan from now"],
            ["[ ] .", "Previous, next day, today"],
          ].map(([k, v]) => (
            <div key={k} className="contents">
              <dt>
                <kbd>{k}</kbd>
              </dt>
              <dd>{v}</dd>
            </div>
          ))}
        </dl>
        <p className="mt-2">
          Lectures in a calendar app?{" "}
          <button
            type="button"
            className="text-ink cursor-pointer underline-offset-2 hover:underline"
            onClick={onOpenTimetable}
          >
            Import your timetable
          </button>
        </p>
      </div>
    </div>
  );
}
