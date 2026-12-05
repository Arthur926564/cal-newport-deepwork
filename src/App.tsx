import { useEffect, useState } from "react";
import { VIEWS, isTyping, viewForKey, type ViewId } from "./lib/nav";
import { useChanged } from "./lib/useChanged";
import { useSessionState } from "./lib/useSessionState";
import { Calm } from "./components/Calm";
import { KeyboardHelp } from "./components/KeyboardHelp";
import { useShutdown } from "./lib/useShutdown";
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
  const [planDate, setPlanDate] = useState<string>();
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
        <p className="mb-5 px-3 font-semibold">Deep Work</p>
        {VIEWS.map((item, i) => (
          <button
            key={item.id}
            type="button"
            data-view={item.id}
            aria-current={view === item.id ? "page" : undefined}
            className="text-muted aria-[current=page]:bg-wash aria-[current=page]:text-ink flex cursor-pointer items-center justify-between rounded-md px-3 py-1.5 text-left aria-[current=page]:font-medium"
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
      </nav>
      <main className="overflow-y-auto">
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
        {view === "settings" && <SettingsView />}
      </main>
      {help && <KeyboardHelp onClose={() => setHelp(false)} />}
    </div>
  );
}
