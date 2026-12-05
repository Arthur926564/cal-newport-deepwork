import { useState } from "react";
import type { EndedSession } from "../../bindings/EndedSession";
import type { SessionLog } from "../../bindings/SessionLog";
import { formatMinutes } from "../../lib/session";
import { ErrorNote } from "../Page";

const QUALITY = ["Scattered", "Shallow", "Steady", "Focused", "Absorbed"] as const;

export function LogForm({
  ended,
  onLog,
}: {
  ended: EndedSession;
  onLog: (entry: SessionLog) => Promise<unknown>;
}) {
  const { session } = ended;
  const measured = Math.floor((session.focusedMs ?? 0) / 60_000);
  const [entry, setEntry] = useState<SessionLog>({
    minutes: Math.min(measured, ended.maxMinutes),
    quality: 3,
    accomplished: "",
    distractionNotes: "",
  });
  const [error, setError] = useState<string>();
  const set = (patch: Partial<SessionLog>) => setEntry((e) => ({ ...e, ...patch }));

  return (
    <form
      aria-label="Log the session"
      className="grid gap-5"
      onSubmit={(e) => {
        e.preventDefault();
        onLog(entry).catch((err: unknown) => setError(String((err as Error).message ?? err)));
      }}
    >
      <div>
        <h2>{session.status === "abandoned" ? "Abandoned session" : "Session ended"}</h2>
        <p className="mt-1 text-lg font-light">{session.intention}</p>
        <p className="text-muted mt-1">
          The timer measured {formatMinutes(measured)} of focus
          {ended.distractionCount > 0 &&
            `, with ${ended.distractionCount} urge${ended.distractionCount === 1 ? "" : "s"} resisted`}
          .
        </p>
      </div>
      <label className="grid max-w-xs gap-1.5">
        Deep minutes to count
        <input
          name="minutes"
          type="number"
          min={0}
          max={ended.maxMinutes}
          className="field"
          value={entry.minutes}
          onChange={(e) => set({ minutes: Number(e.target.value) })}
        />
      </label>
      <fieldset>
        <legend className="mb-1.5">Quality of focus</legend>
        <div className="flex flex-wrap gap-2">
          {QUALITY.map((label, i) => (
            <button
              key={label}
              type="button"
              aria-pressed={entry.quality === i + 1}
              className="btn aria-pressed:border-deep aria-pressed:bg-wash"
              onClick={() => set({ quality: i + 1 })}
            >
              <span className="text-muted">{i + 1}</span> {label}
            </button>
          ))}
        </div>
      </fieldset>
      <label className="grid gap-1.5">
        What got done
        <textarea
          name="accomplished"
          rows={3}
          className="field"
          value={entry.accomplished}
          onChange={(e) => set({ accomplished: e.target.value })}
        />
      </label>
      <label className="grid gap-1.5">
        Distractions you noticed
        <textarea
          name="distractionNotes"
          rows={2}
          className="field"
          placeholder="Checked chat twice when the proof got hard"
          value={entry.distractionNotes}
          onChange={(e) => set({ distractionNotes: e.target.value })}
        />
      </label>
      <ErrorNote message={error} />
      <div>
        <button type="submit" className="btn btn-primary">
          Save log
        </button>
      </div>
    </form>
  );
}
