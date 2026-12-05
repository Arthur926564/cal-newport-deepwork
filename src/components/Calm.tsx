import { useState } from "react";
import type { ShutdownState } from "../bindings/ShutdownState";
import { api } from "../lib/api";
import { clockLabel } from "../lib/timeline";

const time = (ms: number) => {
  const d = new Date(ms);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
};

/** After the shutdown: nothing to do here until tomorrow. */
export function Calm({ state }: { state: ShutdownState }) {
  const [confirming, setConfirming] = useState(false);
  const first = state.tomorrow.find((b) => b.kind === "deep") ?? state.tomorrow[0];
  return (
    <div className="bg-paper text-ink grid h-full place-items-center px-10" data-testid="calm">
      <div className="max-w-md">
        <p className="text-3xl leading-snug font-light">Your workday is over.</p>
        <p className="text-muted mt-3">
          Shutdown complete at {state.completedAt !== null ? time(state.completedAt) : "—"}.
          {first
            ? ` Tomorrow starts with “${first.title || "Untitled"}” at ${clockLabel(first.startMin)}.`
            : ""}
        </p>
        <div className="mt-12">
          {confirming ? (
            <div className="flex flex-wrap items-center gap-3">
              <span className="text-muted">Back to work tonight?</span>
              <button type="button" className="btn" onClick={() => void api.shutdownReopen()}>
                Reopen workday
              </button>
              <button type="button" className="btn" onClick={() => setConfirming(false)}>
                Stay done
              </button>
            </div>
          ) : (
            <button
              type="button"
              className="text-muted cursor-pointer text-sm hover:underline"
              onClick={() => setConfirming(true)}
            >
              Reopen the workday
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
