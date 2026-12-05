import { useState } from "react";
import type { DayPlan } from "../../bindings/DayPlan";
import type { Draft } from "../../bindings/Draft";
import type { PlanBlock } from "../../bindings/PlanBlock";
import { formatMinutes } from "../../lib/session";
import { KINDS, KIND_LABEL, clockLabel, duration, parseClock, totals } from "../../lib/timeline";

export function BlockPanel({
  plan,
  block,
  info,
  canStart,
  onChange,
  onDelete,
  onStart,
  titleRef,
}: {
  plan: DayPlan;
  block: Draft;
  info: PlanBlock | undefined;
  canStart: boolean;
  onChange: (next: Draft) => void;
  onDelete: () => void;
  onStart: () => void;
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
            Delete <kbd>Del</kbd>
          </button>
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

export function DaySummary({ plan, drafts }: { plan: DayPlan; drafts: Draft[] }) {
  const t = totals(drafts);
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
      </div>
    </div>
  );
}
