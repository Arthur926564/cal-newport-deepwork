import { useState } from "react";
import { api } from "../lib/api";
import { errorMessage } from "../lib/errors";

type Status = { ok: boolean; text: string } | undefined;

/** Export everything, or replace everything from an export. */
export function DataSection() {
  const [status, setStatus] = useState<Status>();
  const [pending, setPending] = useState<{ name: string; content: string }>();
  const run = (p: Promise<string>) =>
    p.then(
      (text) => setStatus({ ok: true, text }),
      (e: unknown) => setStatus({ ok: false, text: errorMessage(e) }),
    );

  return (
    <section className="grid max-w-md gap-4" aria-labelledby="data-heading">
      <div>
        <h2 id="data-heading">Your data</h2>
        <p className="text-muted mt-1 text-sm">
          Exports go to your Downloads folder. JSON holds everything and can be imported again; CSV
          gives one file per table for spreadsheets.
        </p>
      </div>
      <div className="flex flex-wrap gap-2">
        <button
          type="button"
          className="btn"
          onClick={() => run(api.exportJson().then((p) => `Exported to ${p}`))}
        >
          Export JSON
        </button>
        <button
          type="button"
          className="btn"
          onClick={() => run(api.exportCsv().then((p) => `Exported to ${p}`))}
        >
          Export CSV
        </button>
        <label className="btn">
          Import JSON…
          <input
            type="file"
            name="importFile"
            accept=".json,application/json"
            className="sr-only"
            onChange={(e) => {
              const file = e.target.files?.[0];
              e.target.value = "";
              if (!file) return;
              setStatus(undefined);
              file.text().then((content) => setPending({ name: file.name, content }));
            }}
          />
        </label>
      </div>
      {pending && (
        <div
          className="border-rule rounded-md border p-4"
          role="alertdialog"
          aria-label="Confirm import"
        >
          <p>
            Replace all your data with <strong>{pending.name}</strong>? Your current data is backed
            up first.
          </p>
          <div className="mt-3 flex gap-2">
            <button
              type="button"
              className="btn btn-primary"
              onClick={() => {
                const { content } = pending;
                setPending(undefined);
                run(
                  api
                    .importJson(content)
                    .then((r) => `Imported ${r.rows} records. Backup: ${r.backup}`),
                );
              }}
            >
              Replace my data
            </button>
            <button type="button" className="btn" onClick={() => setPending(undefined)}>
              Cancel
            </button>
          </div>
        </div>
      )}
      {status && (
        <p
          role="status"
          data-testid="data-status"
          className={`text-sm break-all select-text ${status.ok ? "text-muted" : "text-alert"}`}
        >
          {status.text}
        </p>
      )}
    </section>
  );
}
