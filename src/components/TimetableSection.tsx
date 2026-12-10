import { useState } from "react";
import type { Calendar } from "../bindings/Calendar";
import type { Preview } from "../bindings/Preview";
import { api } from "../lib/api";
import { changeSentence, groupLabel, skippedSentence } from "../lib/calendar";
import { errorMessage } from "../lib/errors";
import { useQuery } from "../lib/useQuery";

type Status = { ok: boolean; text: string } | undefined;

/** A file read and previewed, waiting for "Import" (or "Update" of `calendar`). */
interface Pending {
  fileName: string;
  content: string;
  calendar?: Calendar;
  preview: Preview;
}

/** Import a timetable from an .ics file; update or remove one imported before (D29). */
export function TimetableSection() {
  const calendars = useQuery(api.calendarList);
  const [pending, setPending] = useState<Pending>();
  const [removing, setRemoving] = useState<Calendar>();
  const [status, setStatus] = useState<Status>();
  const fail = (e: unknown) => setStatus({ ok: false, text: errorMessage(e) });

  const pick = (e: React.ChangeEvent<HTMLInputElement>, calendar?: Calendar) => {
    const file = e.target.files?.[0];
    // Cleared, so picking the same file again (after editing it) still reads it.
    e.target.value = "";
    if (!file) return;
    setStatus(undefined);
    setPending(undefined);
    setRemoving(undefined);
    file
      .text()
      .then(async (content) => {
        const preview = await api.calendarPreview(content, file.name, calendar?.id);
        setPending({ fileName: file.name, content, calendar, preview });
      })
      .catch(fail);
  };

  const apply = (p: Pending) => {
    setPending(undefined);
    api
      .calendarImport(p.content, p.fileName, p.calendar?.id)
      .then((r) => {
        calendars.reload();
        setStatus({
          ok: true,
          text: p.calendar
            ? `Updated “${r.calendar.name}”. ${changeSentence(r.change)}`
            : `Imported “${r.calendar.name}”: ${r.change.added} event${r.change.added === 1 ? "" : "s"} from today on.`,
        });
      })
      .catch(fail);
  };

  const remove = (c: Calendar) => {
    setRemoving(undefined);
    api
      .calendarRemove(c.id)
      .then(() => {
        calendars.reload();
        setStatus({ ok: true, text: `Removed “${c.name}” from today on.` });
      })
      .catch(fail);
  };

  return (
    <section className="grid max-w-xl gap-4" aria-labelledby="timetable-heading">
      <div>
        <h2 id="timetable-heading">Timetable</h2>
        <p className="text-muted mt-1 text-sm">
          Import lectures and fixed appointments from a calendar file (.ics: from your
          university&apos;s timetable, Google Calendar, Outlook). They become commitments in your
          plan, a year ahead at most. Nothing is fetched from the internet: when your timetable
          changes, update it from a newer file.
        </p>
      </div>
      <div>
        <label className="btn">
          Import .ics…
          <input
            type="file"
            name="icsFile"
            accept=".ics,text/calendar"
            className="sr-only"
            onChange={(e) => pick(e)}
          />
        </label>
      </div>
      {(calendars.data?.length ?? 0) > 0 && (
        <ul className="grid gap-3" aria-label="Imported timetables">
          {calendars.data?.map((c) => (
            <li key={c.id} className="grid gap-1 text-sm" data-testid="calendar">
              <span>
                <span className="font-medium">{c.name}</span>{" "}
                <span className="text-muted">
                  {c.upcoming} upcoming · from {c.fileName}
                </span>
              </span>
              <span className="flex flex-wrap gap-2">
                <label className="btn px-2.5 py-1 text-sm">
                  Update from file…
                  <input
                    type="file"
                    name={`icsUpdate-${c.id}`}
                    data-testid="ics-update"
                    accept=".ics,text/calendar"
                    className="sr-only"
                    onChange={(e) => pick(e, c)}
                  />
                </label>
                <button
                  type="button"
                  className="btn px-2.5 py-1 text-sm"
                  onClick={() => {
                    setPending(undefined);
                    setRemoving(c);
                  }}
                >
                  Remove from today on
                </button>
              </span>
            </li>
          ))}
        </ul>
      )}
      {removing && (
        <div
          className="border-rule rounded-md border p-4"
          role="alertdialog"
          aria-label="Confirm removal"
        >
          <p>
            Remove <strong>{removing.name}</strong> from today on? Its upcoming events leave your
            plan, except those you changed. Past days stay as they were.
          </p>
          <div className="mt-3 flex gap-2">
            <button type="button" className="btn btn-primary" onClick={() => remove(removing)}>
              Remove
            </button>
            <button type="button" className="btn" onClick={() => setRemoving(undefined)}>
              Cancel
            </button>
          </div>
        </div>
      )}
      {pending && (
        <PreviewPanel
          pending={pending}
          onApply={() => apply(pending)}
          onCancel={() => setPending(undefined)}
        />
      )}
      {status && (
        <p
          role="status"
          data-testid="timetable-status"
          className={`text-sm ${status.ok ? "text-muted" : "text-alert"}`}
        >
          {status.text}
        </p>
      )}
    </section>
  );
}

function PreviewPanel({
  pending,
  onApply,
  onCancel,
}: {
  pending: Pending;
  onApply: () => void;
  onCancel: () => void;
}) {
  const { preview, calendar } = pending;
  const skipped = skippedSentence(preview.skipped);
  const empty = preview.total === 0 && !calendar;
  return (
    <div
      className="border-rule grid gap-3 rounded-md border p-4"
      role="alertdialog"
      aria-label={calendar ? "Confirm update" : "Confirm import"}
      data-testid="timetable-preview"
    >
      <p>
        <strong>{preview.name}</strong>: {preview.total} event{preview.total === 1 ? "" : "s"} from
        today on.
      </p>
      {preview.change && <p data-testid="timetable-change">{changeSentence(preview.change)}</p>}
      {preview.groups.length > 0 && (
        <ul className="max-h-64 overflow-y-auto text-sm" data-testid="timetable-groups">
          {preview.groups.map((g) => (
            <li key={`${g.weekday}-${g.startMin}-${g.endMin}-${g.title}`}>{groupLabel(g)}</li>
          ))}
        </ul>
      )}
      {skipped && <p className="text-muted text-sm">{skipped}</p>}
      {preview.warnings.map((w) => (
        <p key={w} className="text-alert text-sm">
          {w}
        </p>
      ))}
      {empty && <p className="text-muted text-sm">There is nothing from today on to import.</p>}
      <div className="flex gap-2">
        {!empty && (
          <button type="button" className="btn btn-primary" onClick={onApply}>
            {calendar ? "Update" : "Import"}
          </button>
        )}
        <button type="button" className="btn" onClick={onCancel}>
          Cancel
        </button>
      </div>
    </div>
  );
}
