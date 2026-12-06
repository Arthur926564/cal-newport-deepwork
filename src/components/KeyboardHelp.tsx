import { VIEWS } from "../lib/nav";

const GROUPS: [string, [string, string][]][] = [
  [
    "Everywhere",
    [
      [`1–${VIEWS.length}`, "Switch screen"],
      [`Alt 1–${VIEWS.length}`, "Switch screen, even while typing"],
      ["Esc", "Leave a text field"],
      ["?", "Show or hide this list"],
    ],
  ],
  [
    "Focus",
    [
      ["Ctrl Enter", "Start the session"],
      ["Space", "Pause or resume"],
      ["D", "Log an urge you resisted"],
      ["E", "End the session (then Enter, A or Esc)"],
      ["M", "Show or hide the mini window"],
    ],
  ],
  [
    "Plan",
    [
      ["N", "New block"],
      ["J K", "Next, previous block"],
      ["Shift ↑↓", "Move 15 min"],
      ["Alt ↑↓", "Resize 15 min"],
      ["T", "Change kind"],
      ["S", "Start a session from a deep block"],
      ["R", "Re-plan from now"],
      ["[ ] .", "Previous, next day, today"],
    ],
  ],
  ["Shutdown and review", [["Ctrl Enter", "Complete, or next step"]]],
];

export function KeyboardHelp({ onClose }: { onClose: () => void }) {
  return (
    <div
      className="bg-ink/30 fixed inset-0 z-50 grid place-items-center"
      onClick={onClose}
      role="presentation"
    >
      <div
        role="dialog"
        aria-label="Keyboard shortcuts"
        className="bg-sheet border-rule max-h-[85vh] w-[34rem] overflow-y-auto rounded-lg border p-6 shadow-lg"
        onClick={(e) => e.stopPropagation()}
      >
        <h2 className="mb-4 text-lg">Keyboard shortcuts</h2>
        <div className="grid gap-5">
          {GROUPS.map(([title, keys]) => (
            <section key={title}>
              <h3 className="text-muted mb-1.5 text-sm">{title}</h3>
              <dl className="grid grid-cols-[8rem_1fr] gap-x-4 gap-y-1">
                {keys.map(([k, v]) => (
                  <div key={k + v} className="contents">
                    <dt>
                      <kbd>{k}</kbd>
                    </dt>
                    <dd>{v}</dd>
                  </div>
                ))}
              </dl>
            </section>
          ))}
          <p className="text-muted text-sm">
            Global shortcuts (start, log an urge, open the app) are set in Settings.
          </p>
        </div>
      </div>
    </div>
  );
}
