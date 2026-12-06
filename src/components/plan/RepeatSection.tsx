import { useState } from "react";
import type { Draft } from "../../bindings/Draft";
import type { Recurring } from "../../bindings/Recurring";
import type { RecurringChange } from "../../bindings/RecurringChange";
import { api } from "../../lib/api";
import { errorMessage } from "../../lib/errors";
import {
  WEEKDAY_SHORT,
  describeRule,
  endsOnForWeeks,
  isoWeekday,
  lastOccurrence,
  weeksBetween,
} from "../../lib/recurring";
import { shortDate } from "../../lib/scoreboard";

/**
 * How a block repeats: off, or every chosen weekday for a number of weeks. The rule takes
 * the block's title, kind and times; editing a copy changes that day only until you apply
 * it to the upcoming ones.
 */
export function RepeatSection({
  date,
  block,
  rule,
  beforeSave,
}: {
  date: string;
  block: Draft;
  rule: Recurring | undefined;
  /** Waits for the plan's pending edits, so the rule copies what is on screen. */
  beforeSave: () => Promise<void>;
}) {
  const [editing, setEditing] = useState(false);
  const [note, setNote] = useState<{ ok: boolean; text: string }>();
  const differs =
    rule &&
    (rule.title !== block.title.trim() ||
      rule.kind !== block.kind ||
      rule.startMin !== block.startMin ||
      rule.endMin !== block.endMin);

  const done = (change: RecurringChange) => {
    setEditing(false);
    setNote(
      change.skipped.length
        ? {
            ok: false,
            text: `Not added on ${change.skipped.map(shortDate).join(", ")}: something else is planned then.`,
          }
        : undefined,
    );
  };

  if (editing && block.id) {
    const id = block.id;
    return (
      <RepeatForm
        date={date}
        rule={rule}
        onCancel={() => setEditing(false)}
        onSubmit={async (weekdays, endsOn) => {
          await beforeSave();
          const repeat = { weekdays, endsOn };
          done(
            rule
              ? await api.recurringUpdate(rule.id, date, id, repeat)
              : await api.recurringCreate(date, id, repeat),
          );
        }}
      />
    );
  }

  return (
    <div className="grid gap-2 text-sm" data-testid="repeat">
      {rule ? (
        <>
          <p>
            <span aria-hidden className="mr-1.5">
              ↻
            </span>
            {describeRule(rule)}
          </p>
          {differs && (
            <p className="text-muted">
              Changed on this day only. Apply it to change the following ones too.
            </p>
          )}
          <div className="flex flex-wrap gap-2">
            <button type="button" className="btn px-2.5 py-1" onClick={() => setEditing(true)}>
              {differs ? "Apply to following…" : "Change repeat…"}
            </button>
          </div>
        </>
      ) : (
        block.id && (
          <div>
            <button type="button" className="btn px-2.5 py-1" onClick={() => setEditing(true)}>
              Repeat weekly…
            </button>
          </div>
        )
      )}
      {note && (
        <p role="status" className={note.ok ? "text-muted" : "text-alert"}>
          {note.text}
        </p>
      )}
    </div>
  );
}

function RepeatForm({
  date,
  rule,
  onCancel,
  onSubmit,
}: {
  date: string;
  rule: Recurring | undefined;
  onCancel: () => void;
  onSubmit: (weekdays: number[], endsOn: string | null) => Promise<void>;
}) {
  const startsOn = rule?.startsOn ?? date;
  const [weekdays, setWeekdays] = useState<number[]>(rule?.weekdays ?? [isoWeekday(date)]);
  const [weeks, setWeeks] = useState(
    rule ? (rule.endsOn ? String(weeksBetween(startsOn, rule.endsOn)) : "") : "14",
  );
  const [error, setError] = useState<string>();
  const n = Number(weeks);
  const endsOn = weeks.trim() && n >= 1 ? endsOnForWeeks(startsOn, Math.floor(n)) : null;
  const toggle = (d: number) =>
    setWeekdays((ds) => (ds.includes(d) ? ds.filter((x) => x !== d) : [...ds, d]));

  return (
    <form
      className="border-rule grid gap-3 rounded-md border p-3 text-sm"
      aria-label="Repeat weekly"
      onSubmit={(e) => {
        e.preventDefault();
        if (weekdays.length === 0) return setError("Pick at least one day.");
        onSubmit(weekdays, endsOn).catch((err: unknown) => setError(errorMessage(err)));
      }}
    >
      <div role="group" aria-label="Days" className="flex flex-wrap gap-1">
        {WEEKDAY_SHORT.map((name, i) => (
          <button
            key={name}
            type="button"
            aria-pressed={weekdays.includes(i + 1)}
            className="btn aria-pressed:border-deep aria-pressed:bg-wash px-2 py-0.5 text-xs"
            onClick={() => toggle(i + 1)}
          >
            {name}
          </button>
        ))}
      </div>
      <label className="flex items-center gap-2">
        For
        <input
          name="repeatWeeks"
          type="number"
          min={1}
          max={104}
          className="field w-20 py-1"
          placeholder="—"
          value={weeks}
          onChange={(e) => setWeeks(e.target.value)}
        />
        weeks
      </label>
      <p className="text-muted">
        {endsOn
          ? `From ${shortDate(startsOn)}, the last one on ${shortDate(lastOccurrence(weekdays, endsOn))}.`
          : "No end: it repeats until you stop it."}
        {rule &&
          " From this day on, days you haven't changed follow; earlier days stay as they are."}
      </p>
      <div className="flex flex-wrap gap-2">
        <button type="submit" className="btn btn-primary px-2.5 py-1">
          {rule ? "Apply to this and following" : "Repeat"}
        </button>
        <button type="button" className="btn px-2.5 py-1" onClick={onCancel}>
          Cancel
        </button>
      </div>
      {error && (
        <p role="alert" className="text-alert">
          {error}
        </p>
      )}
    </form>
  );
}
