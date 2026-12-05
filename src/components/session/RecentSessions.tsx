import type { Session } from "../../bindings/Session";
import { formatMinutes } from "../../lib/session";

function counted(s: Session): string {
  if (s.loggedMinutes === null) return "Not logged";
  return formatMinutes(Number(s.loggedMinutes));
}

export function RecentSessions({ sessions }: { sessions: Session[] }) {
  if (sessions.length === 0) {
    return <p className="text-muted">Finished sessions appear here.</p>;
  }
  return (
    <ul className="divide-rule border-rule divide-y border-y" aria-label="Recent sessions">
      {sessions.map((s) => (
        <li key={s.id} className="grid grid-cols-[6.5rem_1fr_auto] items-baseline gap-4 py-2.5">
          <span className="text-muted">{s.localDate}</span>
          <span className="truncate">
            {s.intention}
            {s.status === "abandoned" && <span className="text-muted"> (abandoned)</span>}
          </span>
          <span className={s.loggedMinutes === null ? "text-muted" : ""}>
            {counted(s)}
            {s.quality !== null && <span className="text-muted"> · quality {s.quality}</span>}
          </span>
        </li>
      ))}
    </ul>
  );
}
