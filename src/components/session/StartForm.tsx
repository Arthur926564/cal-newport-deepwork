import { useEffect, useRef, useState } from "react";
import type { NewSession } from "../../bindings/NewSession";
import { SESSION_PRESETS } from "../../lib/session";
import { ErrorNote } from "../Page";

export function StartForm({
  defaultMinutes,
  initial,
  focusSignal,
  onStart,
}: {
  defaultMinutes: number;
  initial?: Partial<NewSession>;
  /** Changes when the tray or a shortcut asks to start: focus the intention field. */
  focusSignal: number;
  onStart: (session: NewSession) => Promise<unknown>;
}) {
  const [draft, setDraft] = useState<NewSession>({
    intention: "",
    location: "",
    rules: "",
    plannedMinutes: defaultMinutes,
    ...initial,
  });
  const [error, setError] = useState<string>();
  const intention = useRef<HTMLTextAreaElement>(null);
  const set = (patch: Partial<NewSession>) => setDraft((d) => ({ ...d, ...patch }));

  useEffect(() => intention.current?.focus(), [focusSignal]);

  const submit = () => {
    setError(undefined);
    onStart(draft).catch((e: unknown) => setError(String((e as Error).message ?? e)));
  };

  return (
    <form
      aria-label="Start a deep session"
      className="grid gap-5"
      onSubmit={(e) => {
        e.preventDefault();
        submit();
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
          e.preventDefault();
          submit();
        }
      }}
    >
      <label className="grid gap-1.5">
        <span className="font-medium">What will you produce?</span>
        <textarea
          ref={intention}
          name="intention"
          rows={2}
          className="field words text-xl"
          placeholder="A finished draft of the methods section"
          value={draft.intention}
          onChange={(e) => set({ intention: e.target.value })}
        />
      </label>
      <div className="grid grid-cols-2 gap-5">
        <label className="grid gap-1.5">
          Where
          <input
            name="location"
            className="field"
            placeholder="Desk, headphones on"
            value={draft.location}
            onChange={(e) => set({ location: e.target.value })}
          />
        </label>
        <label className="grid gap-1.5">
          Rules
          <input
            name="rules"
            className="field"
            placeholder="No email, phone in the other room"
            value={draft.rules}
            onChange={(e) => set({ rules: e.target.value })}
          />
        </label>
      </div>
      <fieldset className="grid gap-1.5">
        <legend className="mb-1.5">Length</legend>
        <div className="flex flex-wrap items-center gap-2">
          {SESSION_PRESETS.map((m) => (
            <button
              key={m}
              type="button"
              aria-pressed={draft.plannedMinutes === m}
              className="btn aria-pressed:border-deep aria-pressed:bg-wash"
              onClick={() => set({ plannedMinutes: m })}
            >
              {m} min
            </button>
          ))}
          <label className="text-muted ml-2 flex items-center gap-2">
            <input
              name="plannedMinutes"
              type="number"
              min={1}
              max={720}
              className="field w-20"
              value={draft.plannedMinutes}
              onChange={(e) => set({ plannedMinutes: Number(e.target.value) })}
            />
            minutes
          </label>
        </div>
      </fieldset>
      <ErrorNote message={error} />
      <div className="flex items-center gap-3">
        <button type="submit" className="btn btn-primary">
          Start session
        </button>
        <span className="text-muted text-sm">
          <kbd>Ctrl</kbd> <kbd>Enter</kbd>
        </span>
      </div>
    </form>
  );
}
