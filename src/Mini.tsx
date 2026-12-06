import type { ReactNode } from "react";
import { api } from "./lib/api";
import { errorMessage } from "./lib/errors";
import { minutesLeft, remainingMs, sessionProgress } from "./lib/session";
import { useNow } from "./lib/useNow";
import { useSessionState } from "./lib/useSessionState";

const UNIT = { left: "min", up: "min left", over: "min over" } as const;

/**
 * The mini window: one line, 48 px tall. Minutes left and your intention; nothing ticks
 * every second. The window fills with water from the bottom as focus time accrues. The
 * controls appear when you reach for them, so at rest the intention gets the room.
 */
export function Mini() {
  const { open } = useSessionState();
  // Minutes only, so a refresh every 15 s is plenty.
  const now = useNow(open?.session.status === "running", 15_000);
  if (!open) return <div data-depth="deep" className="bg-paper h-full" />;

  const paused = open.session.status === "paused";
  const run = (p: Promise<unknown>) => p.catch((e: unknown) => console.error(errorMessage(e)));
  const left = minutesLeft(remainingMs(open, now));
  const progress = sessionProgress(open, now);

  return (
    <div
      data-depth="deep"
      data-paused={paused || undefined}
      className="bg-paper text-ink group relative isolate h-full overflow-hidden select-none"
    >
      {/* Risen water: how much of the planned time you have spent under. A tint without a
          surface line, which would strike through the text in a window this thin. */}
      <div
        aria-hidden
        data-testid="mini-water"
        className="absolute inset-x-0 bottom-0 -z-10 transition-[height] duration-1000 ease-out"
        style={{
          height: `${progress * 100}%`,
          background: `color-mix(in srgb, var(--deep) ${paused ? 8 : 17}%, var(--paper))`,
        }}
      />

      <div className="flex h-full items-center gap-3 pr-2 pl-3.5">
        <p
          className={`flex shrink-0 items-baseline gap-1 whitespace-nowrap ${paused ? "text-muted" : ""}`}
        >
          <span
            className="text-[1.7rem] leading-none font-light tracking-tight"
            data-testid="mini-time"
          >
            {left.state === "over" ? `+${left.minutes}` : left.minutes}
          </span>
          <span className="text-muted text-[0.7rem]">{UNIT[left.state]}</span>
        </p>
        <span aria-hidden className="bg-rule h-5 w-px shrink-0" />
        <p
          className="words min-w-0 flex-1 truncate text-[0.9rem]"
          title={open.session.intention}
          data-testid="mini-intention"
        >
          {open.session.intention}
        </p>
        {paused && (
          <span
            className="text-muted shrink-0 text-xs group-hover:hidden"
            data-testid="mini-paused"
          >
            Paused
          </span>
        )}
        {/* In the layout only on hover: buttons work without focus (D22), JS clicks too. */}
        <div className="text-muted hidden shrink-0 items-center gap-0.5 group-hover:flex">
          <MiniButton label="Log an urge you resisted" onClick={() => run(api.recordDistraction())}>
            <span className="px-0.5 text-xs">
              Urge <span data-testid="mini-urges">{open.distractionCount}</span>
            </span>
          </MiniButton>
          <MiniButton
            label={paused ? "Resume" : "Pause"}
            onClick={() => run(paused ? api.resumeSession() : api.pauseSession())}
          >
            {paused ? <PlayIcon /> : <PauseIcon />}
            <span className="sr-only">{paused ? "Resume" : "Pause"}</span>
          </MiniButton>
          <MiniButton label="Open Deep Work" onClick={() => run(api.showMain())}>
            <OpenIcon />
            <span className="sr-only">Open</span>
          </MiniButton>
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
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      title={label}
      aria-label={label}
      onClick={onClick}
      className="hover:text-ink hover:bg-wash grid h-7 min-w-7 cursor-pointer place-items-center rounded-full px-1.5 transition-colors duration-150 active:translate-y-px"
    >
      {children}
    </button>
  );
}

const icon = {
  width: 14,
  height: 14,
  viewBox: "0 0 14 14",
  "aria-hidden": true,
  fill: "currentColor",
} as const;

function PauseIcon() {
  return (
    <svg {...icon}>
      <rect x="3" y="2.5" width="2.5" height="9" rx="0.75" />
      <rect x="8.5" y="2.5" width="2.5" height="9" rx="0.75" />
    </svg>
  );
}

function PlayIcon() {
  return (
    <svg {...icon}>
      <path d="M4 2.6v8.8a.6.6 0 0 0 .9.5l7-4.4a.6.6 0 0 0 0-1L4.9 2.1a.6.6 0 0 0-.9.5Z" />
    </svg>
  );
}

function OpenIcon() {
  return (
    <svg {...icon} fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round">
      <path d="M5.5 2.5h6v6M11.5 2.5 4 10" />
      <path d="M2.5 6v5.5H8" opacity="0.6" />
    </svg>
  );
}
