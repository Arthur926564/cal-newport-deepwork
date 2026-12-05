import { api } from "./lib/api";
import { errorMessage } from "./lib/errors";
import { formatMinutesLeft, remainingMs } from "./lib/session";
import { useNow } from "./lib/useNow";
import { useSessionState } from "./lib/useSessionState";

/**
 * The mini window: your intention and the minutes left, nothing that ticks every second.
 * Dim until you reach for it.
 */
export function Mini() {
  const { open } = useSessionState();
  // Minutes only, so a refresh every 15 s is plenty.
  const now = useNow(open?.session.status === "running", 15_000);
  if (!open) return <div data-depth="deep" className="bg-paper h-full" />;

  const paused = open.session.status === "paused";
  const run = (p: Promise<unknown>) => p.catch((e: unknown) => console.error(errorMessage(e)));

  return (
    <div data-depth="deep" className="bg-paper text-ink group h-full select-none">
      {/* Only the content dims; the window itself stays solid deep water. */}
      <div className="flex h-full flex-col justify-between px-4 py-3 opacity-55 transition-opacity duration-300 group-hover:opacity-100">
        <div className="flex items-baseline justify-between gap-3">
          <p
            className="words min-w-0 truncate text-sm"
            title={open.session.intention}
            data-testid="mini-intention"
          >
            {open.session.intention}
          </p>
          {paused && <span className="text-muted shrink-0 text-xs">Paused</span>}
        </div>
        <div className="flex items-end justify-between gap-3 whitespace-nowrap">
          <p
            className={`text-2xl leading-none font-light ${paused ? "text-muted" : ""}`}
            data-testid="mini-time"
          >
            {formatMinutesLeft(remainingMs(open, now))}
          </p>
          <div className="flex items-center gap-1">
            <MiniButton
              label={paused ? "Resume" : "Pause"}
              onClick={() => run(paused ? api.resumeSession() : api.pauseSession())}
            >
              {paused ? "Resume" : "Pause"}
            </MiniButton>
            <MiniButton
              label="Log an urge you resisted"
              onClick={() => run(api.recordDistraction())}
            >
              Urge <span data-testid="mini-urges">{open.distractionCount}</span>
            </MiniButton>
            <MiniButton label="Open Deep Work" onClick={() => run(api.showMain())}>
              ↗
            </MiniButton>
          </div>
        </div>
      </div>
    </div>
  );
}

function MiniButton({
  label,
  onClick,
  children,
}: {
  label: string;
  onClick: () => void;
  children: React.ReactNode;
}) {
  return (
    <button
      type="button"
      title={label}
      aria-label={label}
      onClick={onClick}
      className="border-rule hover:border-deep cursor-pointer rounded border px-2 py-0.5 text-xs transition-colors duration-150 active:translate-y-px"
    >
      {children}
    </button>
  );
}
