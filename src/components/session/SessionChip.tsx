import type { OpenSession } from "../../bindings/OpenSession";
import { formatClock, remainingMs } from "../../lib/session";
import { useNow } from "../../lib/useNow";

/** The session, kept in view while you look at another screen. */
export function SessionChip({ open, onClick }: { open: OpenSession; onClick: () => void }) {
  const paused = open.session.status === "paused";
  const now = useNow(!paused);
  return (
    <button
      type="button"
      onClick={onClick}
      data-testid="session-chip"
      className="border-rule hover:border-deep mt-auto flex cursor-pointer flex-col items-start rounded-md border px-3 py-2 text-left transition-colors duration-150"
    >
      <span className="text-muted text-xs">{paused ? "Paused" : "In session"}</span>
      <span className="text-lg font-light">{formatClock(remainingMs(open, now))}</span>
    </button>
  );
}
