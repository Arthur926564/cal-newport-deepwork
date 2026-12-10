import { useEffect, useState } from "react";
import { VIEWS, isTyping, viewForKey, type ViewId } from "./lib/nav";
import { api } from "./lib/api";
import { useChanged } from "./lib/useChanged";
import { useQuery } from "./lib/useQuery";
import { useSessionState } from "./lib/useSessionState";
import { Calm } from "./components/Calm";
import { Mark } from "./components/Mark";
import { SessionChip } from "./components/session/SessionChip";
import { KeyboardHelp } from "./components/KeyboardHelp";
import { useShutdown } from "./lib/useShutdown";
import { useTheme } from "./lib/theme";
import { BlockingView } from "./views/BlockingView";
import { Focus } from "./views/Focus";
import { ReviewView } from "./views/ReviewView";
import { ShutdownView } from "./views/ShutdownView";
import { PlanView } from "./views/PlanView";
import { ScoreboardView } from "./views/ScoreboardView";
import { SettingsView } from "./views/SettingsView";

export function App() {
  const [view, setView] = useState<ViewId>("focus");
  const sessions = useSessionState();
  const shutdown = useShutdown();
  const info = useQuery(api.appInfo);
  useTheme();
  const [planDate, setPlanDate] = useState<string>();
  // A section of Settings to bring into view when a link elsewhere opens it.
  const [settingsSection, setSettingsSection] = useState<string>();
  // While a session is open the whole app goes deep; see `[data-depth]` in index.css.
  const deep = sessions.open !== null;

  const [help, setHelp] = useState(false);
  const [startSignal, setStartSignal] = useState(0);
  const [endRequested, setEndRequested] = useState(false);
  useChanged(["focus-start", "focus-end"], (topic) => {
    setView("focus");
    if (topic === "focus-start") setStartSignal((n) => n + 1);
    else setEndRequested(true);
  });

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      // Escape leaves a text field so single-key shortcuts work again.
      if (event.key === "Escape" && isTyping(event.target)) {
        (event.target as HTMLElement).blur();
        return;
      }
      if (event.key === "?" && !isTyping(event.target)) {
        event.preventDefault();
        setHelp((h) => !h);
        return;
      }
      if (event.key === "Escape") setHelp(false);
      const next = viewForKey(event);
      if (next) {
        event.preventDefault();
        if (next === "plan") setPlanDate(undefined);
        setView(next);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  if (shutdown.state?.done && !deep) return <Calm state={shutdown.state} />;

  return (
    <div
      data-depth={deep ? "deep" : "surface"}
      className="bg-paper text-ink grid h-full grid-cols-[11.5rem_1fr] transition-colors duration-700"
    >
      <nav aria-label="Main" className="border-rule flex flex-col gap-0.5 border-r px-3 py-6">
        <p className="mb-6 flex items-start gap-2.5 px-3 font-semibold">
          <Mark />
          <span>
            Cloister
            {info.data?.dev && (
              <span className="text-muted block text-xs font-normal" data-testid="dev-badge">
                dev build
              </span>
            )}
          </span>
        </p>
        {VIEWS.map((item, i) => (
          <button
            key={item.id}
            type="button"
            data-view={item.id}
            aria-current={view === item.id ? "page" : undefined}
            className="text-muted hover:text-ink hover:bg-wash/50 aria-[current=page]:bg-wash aria-[current=page]:text-ink flex cursor-pointer items-center justify-between rounded-md px-3 py-1.5 text-left transition-colors duration-150 aria-[current=page]:font-medium"
            onClick={() => {
              if (item.id === "plan") setPlanDate(undefined);
              setView(item.id);
            }}
          >
            {item.label}
            <kbd aria-hidden title={`${i + 1} or Alt+${i + 1}`}>
              {i + 1}
            </kbd>
          </button>
        ))}
        {sessions.open && view !== "focus" && (
          <SessionChip open={sessions.open} onClick={() => setView("focus")} />
        )}
      </nav>
      <main className="overflow-y-auto">
        <div key={view} className="view-in h-full">
          {view === "focus" && (
            <Focus
              sessions={sessions}
              requests={{
                startSignal,
                endRequested: endRequested && deep,
                clearEndRequest: () => setEndRequested(false),
              }}
            />
          )}
          {view === "plan" && (
            <PlanView
              key={planDate ?? "today"}
              initialDate={planDate}
              hasOpenSession={deep}
              onSessionStarted={() => setView("focus")}
              onOpenTimetable={() => {
                setSettingsSection("timetable");
                setView("settings");
              }}
            />
          )}
          {view === "scoreboard" && <ScoreboardView />}
          {view === "shutdown" && (
            <ShutdownView
              state={shutdown.state}
              onOpenPlan={(date) => {
                setPlanDate(date);
                setView("plan");
              }}
            />
          )}
          {view === "review" && <ReviewView />}
          {view === "blocking" && <BlockingView />}
          {view === "settings" && (
            <SettingsView
              section={settingsSection}
              onSectionShown={() => setSettingsSection(undefined)}
            />
          )}
        </div>
      </main>
      {help && <KeyboardHelp onClose={() => setHelp(false)} />}
    </div>
  );
}
