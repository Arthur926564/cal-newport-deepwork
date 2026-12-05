import { useEffect, useState, type ComponentType } from "react";
import { VIEWS, viewForKey, type ViewId } from "./lib/nav";
import { Focus } from "./views/Focus";
import { SettingsView } from "./views/SettingsView";

const SCREENS: Record<ViewId, ComponentType> = {
  focus: Focus,
  settings: SettingsView,
};

export function App() {
  const [view, setView] = useState<ViewId>("focus");
  const Screen = SCREENS[view];

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const next = viewForKey(event);
      if (next) {
        event.preventDefault();
        setView(next);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <div className="grid h-full grid-cols-[11.5rem_1fr]">
      <nav aria-label="Main" className="border-rule flex flex-col gap-0.5 border-r px-3 py-6">
        <p className="mb-5 px-3 font-semibold">Deep Work</p>
        {VIEWS.map((item, i) => (
          <button
            key={item.id}
            type="button"
            data-view={item.id}
            aria-current={view === item.id ? "page" : undefined}
            className="text-muted aria-[current=page]:bg-wash aria-[current=page]:text-ink flex cursor-pointer items-center justify-between rounded-md px-3 py-1.5 text-left aria-[current=page]:font-medium"
            onClick={() => setView(item.id)}
          >
            {item.label}
            <kbd aria-hidden>{i + 1}</kbd>
          </button>
        ))}
      </nav>
      <main className="overflow-y-auto">
        <Screen />
      </main>
    </div>
  );
}
