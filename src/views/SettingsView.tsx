import { useEffect, useState } from "react";
import type { Settings } from "../bindings/Settings";
import { DataSection } from "../components/DataSection";
import { TimetableSection } from "../components/TimetableSection";
import { ErrorNote, Page } from "../components/Page";
import { api } from "../lib/api";
import { WEEKDAYS } from "../lib/dates";
import { errorMessage } from "../lib/errors";
import { THEMES, useTheme } from "../lib/theme";
import { useQuery } from "../lib/useQuery";
import type { Theme } from "../bindings/Theme";

export function SettingsView({
  section,
  onSectionShown,
}: {
  /** The id of a section to scroll to, once. */
  section?: string;
  onSectionShown?: () => void;
} = {}) {
  const settings = useQuery(api.getSettings);
  const info = useQuery(api.appInfo);
  // Once the form above has loaded, so the section doesn't move after the scroll.
  const loaded = settings.data !== undefined;
  useEffect(() => {
    if (!section || !loaded) return;
    document.getElementById(section)?.scrollIntoView({ block: "start" });
    onSectionShown?.();
  }, [section, loaded, onSectionShown]);
  return (
    <Page title="Settings">
      <ErrorNote message={settings.error} />
      <ThemePicker />
      {settings.data && <SettingsForm initial={settings.data} />}
      <div id="timetable" className="border-rule mt-12 scroll-mt-8 border-t pt-8">
        <TimetableSection />
      </div>
      <div className="border-rule mt-12 border-t pt-8">
        <DataSection />
      </div>
      {info.data && (
        <p className="text-muted mt-10 text-sm">
          Version {info.data.version}. Your data is in <code>{info.data.dataDir}</code>
        </p>
      )}
    </Page>
  );
}

const HOTKEYS = [
  ["hotkeyStart", "Start or pause a session", "--toggle"],
  ["hotkeyDistraction", "Log a distraction", "--distraction"],
  ["hotkeyOpen", "Open Cloister", "--show"],
] as const;

function SettingsForm({ initial }: { initial: Settings }) {
  const [draft, setDraft] = useState(initial);
  const [status, setStatus] = useState<{ ok: boolean; text: string }>();
  const set = (patch: Partial<Settings>) => {
    setDraft({ ...draft, ...patch });
    setStatus(undefined);
  };

  return (
    <form
      className="grid max-w-md gap-8"
      onSubmit={(e) => {
        e.preventDefault();
        // The theme saves on its own as soon as you pick it; keep whatever is stored.
        api
          .getSettings()
          .then((stored) => api.saveSettings({ ...draft, theme: stored.theme }))
          .then(
            ({ settings, hotkeyErrors }) => {
              setDraft(settings);
              setStatus(
                hotkeyErrors.length
                  ? {
                      ok: false,
                      text: `Saved, but some shortcuts failed: ${hotkeyErrors.join("; ")}`,
                    }
                  : { ok: true, text: "Settings saved" },
              );
            },
            (err: unknown) => setStatus({ ok: false, text: errorMessage(err) }),
          );
      }}
    >
      <fieldset className="grid gap-5">
        <legend className="mb-3 font-semibold">Days and weeks</legend>
        <label className="grid gap-1.5">
          A new day starts at
          <select
            name="dayStartHour"
            className="field"
            value={draft.dayStartHour}
            onChange={(e) => set({ dayStartHour: Number(e.target.value) })}
          >
            {Array.from({ length: 13 }, (_, h) => (
              <option key={h} value={h}>
                {String(h).padStart(2, "0")}:00
              </option>
            ))}
          </select>
        </label>
        <label className="grid gap-1.5">
          Weeks start on
          <select
            name="weekStartsOn"
            className="field"
            value={draft.weekStartsOn}
            onChange={(e) => set({ weekStartsOn: Number(e.target.value) })}
          >
            {WEEKDAYS.map((name, i) => (
              <option key={name} value={i + 1}>
                {name}
              </option>
            ))}
          </select>
        </label>
        <label className="grid gap-1.5">
          New sessions last (minutes)
          <input
            name="defaultSessionMinutes"
            type="number"
            min={1}
            max={720}
            className="field"
            value={draft.defaultSessionMinutes}
            onChange={(e) => set({ defaultSessionMinutes: Number(e.target.value) })}
          />
        </label>
      </fieldset>

      <fieldset className="grid gap-3">
        <legend className="mb-3 font-semibold">During a session</legend>
        <label className="flex items-start gap-3">
          <input
            type="checkbox"
            name="miniWindow"
            className="accent-deep mt-1 size-4"
            checked={draft.miniWindow}
            onChange={(e) => set({ miniWindow: e.target.checked })}
          />
          <span>
            Show the mini window when you switch away
            <span className="text-muted block text-sm">
              A small timer with your intention and the minutes left. <kbd>M</kbd> or{" "}
              <code>cloister --mini</code> toggles it.
            </span>
          </span>
        </label>
      </fieldset>

      <fieldset className="grid gap-5">
        <legend className="mb-1 font-semibold">Reminders</legend>
        <p className="text-muted text-sm">
          The only notifications besides the end of a session. Leave a time empty to turn one off.
        </p>
        <label className="grid gap-1.5">
          Remind me to shut down at
          <input
            name="shutdownTime"
            className="field"
            placeholder="17:30"
            value={draft.shutdownTime}
            onChange={(e) => set({ shutdownTime: e.target.value })}
          />
        </label>
        <div className="grid grid-cols-2 gap-3">
          <label className="grid gap-1.5">
            Weekly review on
            <select
              name="reviewWeekday"
              className="field"
              value={draft.reviewWeekday}
              onChange={(e) => set({ reviewWeekday: Number(e.target.value) })}
            >
              {WEEKDAYS.map((name, i) => (
                <option key={name} value={i + 1}>
                  {name}
                </option>
              ))}
            </select>
          </label>
          <label className="grid gap-1.5">
            at
            <input
              name="reviewTime"
              className="field"
              placeholder="15:00"
              value={draft.reviewTime}
              onChange={(e) => set({ reviewTime: e.target.value })}
            />
          </label>
        </div>
      </fieldset>

      <fieldset className="grid gap-5">
        <legend className="mb-1 font-semibold">Global shortcuts</legend>
        <p className="text-muted text-sm">
          Leave a field empty to turn that shortcut off. On Wayland, bind the command shown under
          each field in your compositor instead.
        </p>
        {HOTKEYS.map(([key, label, flag]) => (
          <label key={key} className="grid gap-1.5">
            {label}
            <input
              name={key}
              className="field"
              value={draft[key]}
              onChange={(e) => set({ [key]: e.target.value })}
            />
            <code className="text-muted text-sm">cloister {flag}</code>
          </label>
        ))}
      </fieldset>

      <div className="flex items-center gap-4">
        <button type="submit" className="btn btn-primary">
          Save settings
        </button>
        {status && (
          <span role="status" className={status.ok ? "text-muted" : "text-alert"}>
            {status.text}
          </span>
        )}
      </div>
    </form>
  );
}

/** Fixed colours, so each choice previews itself whatever the current theme. */
const SWATCH: Record<Exclude<Theme, "system">, { paper: string; ink: string; deep: string }> = {
  light: { paper: "#edf1f2", ink: "#152732", deep: "#1c5273" },
  dark: { paper: "#101a21", ink: "#dbe6ea", deep: "#6fb0cf" },
};

function Swatch({ theme }: { theme: Theme }) {
  const half = (t: keyof typeof SWATCH, clip?: string) => (
    <span
      className="absolute inset-0 grid content-center gap-1 px-2"
      style={{ background: SWATCH[t].paper, clipPath: clip }}
    >
      <span className="h-1 w-7 rounded-full" style={{ background: SWATCH[t].ink }} />
      <span className="h-1 w-4 rounded-full" style={{ background: SWATCH[t].deep }} />
    </span>
  );
  return (
    <span className="border-rule relative block h-10 w-16 overflow-hidden rounded border">
      {theme === "system" ? (
        <>
          {half("light")}
          {half("dark", "polygon(100% 0, 100% 100%, 0 100%)")}
        </>
      ) : (
        half(theme)
      )}
    </span>
  );
}

function ThemePicker() {
  const { theme, choose, error } = useTheme();
  return (
    <fieldset className="mb-10 grid max-w-md gap-3">
      <legend className="mb-3 font-semibold">Appearance</legend>
      <div role="radiogroup" aria-label="Theme" className="flex gap-3">
        {THEMES.map(({ id, label }) => (
          <label
            key={id}
            className="group has-[:checked]:text-ink text-muted grid cursor-pointer justify-items-start gap-1.5 text-sm"
          >
            <input
              type="radio"
              name="theme"
              value={id}
              className="peer sr-only"
              checked={theme === id}
              onChange={() => void choose(id)}
            />
            <span className="group-hover:outline-rule peer-checked:outline-deep! rounded-md outline-2 outline-offset-2 outline-transparent transition-[outline-color] duration-150 peer-focus-visible:outline-deep">
              <Swatch theme={id} />
            </span>
            {label}
          </label>
        ))}
      </div>
      <p className="text-muted text-sm">
        Sessions always sink into deep water, whatever you pick here.
      </p>
      {error && (
        <p role="alert" className="text-alert text-sm">
          {error}
        </p>
      )}
    </fieldset>
  );
}
