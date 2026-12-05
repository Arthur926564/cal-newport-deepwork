import { useState } from "react";
import type { Settings } from "../bindings/Settings";
import { DataSection } from "../components/DataSection";
import { ErrorNote, Page } from "../components/Page";
import { api } from "../lib/api";
import { WEEKDAYS } from "../lib/dates";
import { errorMessage } from "../lib/errors";
import { useQuery } from "../lib/useQuery";

export function SettingsView() {
  const settings = useQuery(api.getSettings);
  const info = useQuery(api.appInfo);
  return (
    <Page title="Settings">
      <ErrorNote message={settings.error} />
      {settings.data && <SettingsForm initial={settings.data} />}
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
  ["hotkeyOpen", "Open Deep Work", "--show"],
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
        api.saveSettings(draft).then(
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
              <code>deepwork --mini</code> toggles it.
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
            <code className="text-muted text-sm">deepwork {flag}</code>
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
