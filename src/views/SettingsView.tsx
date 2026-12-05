import { useState } from "react";
import type { Settings } from "../bindings/Settings";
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
      {info.data && (
        <p className="text-muted mt-10 text-sm">
          Version {info.data.version}. Your data is in <code>{info.data.dataDir}</code>
        </p>
      )}
    </Page>
  );
}

function SettingsForm({ initial }: { initial: Settings }) {
  const [draft, setDraft] = useState(initial);
  const [status, setStatus] = useState<{ ok: boolean; text: string }>();
  const set = (patch: Partial<Settings>) => {
    setDraft({ ...draft, ...patch });
    setStatus(undefined);
  };

  return (
    <form
      className="grid max-w-sm gap-5"
      onSubmit={(e) => {
        e.preventDefault();
        api.saveSettings(draft).then(
          (saved) => {
            setDraft(saved);
            setStatus({ ok: true, text: "Settings saved" });
          },
          (err: unknown) => setStatus({ ok: false, text: errorMessage(err) }),
        );
      }}
    >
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
