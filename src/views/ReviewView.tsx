import { useState } from "react";
import type { ReviewData } from "../bindings/ReviewData";
import type { Session } from "../bindings/Session";
import { ErrorNote, Page } from "../components/Page";
import { WeekChart } from "../components/scoreboard/WeekChart";
import { api } from "../lib/api";
import { WEEKDAYS } from "../lib/dates";
import { errorMessage } from "../lib/errors";
import { REVIEW_STEPS, busiestHours, targetHours } from "../lib/review";
import { shortDate, weekdayShort } from "../lib/scoreboard";
import { formatMinutes } from "../lib/session";
import { clockLabel, parseClock } from "../lib/timeline";
import { useChanged } from "../lib/useChanged";
import { useQuery } from "../lib/useQuery";

export function ReviewView() {
  const data = useQuery(api.review);
  useChanged(["review", "plan", "sessions", "settings"], data.reload);
  if (!data.data) return <ErrorNote message={data.error} />;
  return <Review key={data.data.week.start} data={data.data} />;
}

function Review({ data }: { data: ReviewData }) {
  const [step, setStep] = useState(0);
  const [wentWell, setWentWell] = useState(data.review?.wentWell ?? "");
  const [toChange, setToChange] = useState(data.review?.toChange ?? "");
  const [hours, setHours] = useState(
    targetHours(data.review?.nextTargetMinutes ?? data.nextWeekTarget),
  );
  const [error, setError] = useState<string>();
  const completed = data.review?.completedAt != null;
  const input = () => ({
    weekStart: data.week.start,
    wentWell,
    toChange,
    nextTargetMinutes: Math.round(hours * 60),
  });
  const save = (complete: boolean) =>
    api.saveReview(input(), complete).then(
      () => setError(undefined),
      (e: unknown) => setError(errorMessage(e)),
    );
  const go = (to: number) => {
    void save(false);
    setStep(to);
  };
  const id = REVIEW_STEPS[step]?.id;
  const last = step === REVIEW_STEPS.length - 1;

  return (
    <Page title={`Week of ${shortDate(data.week.start)}`}>
      <p className="text-muted -mt-5 mb-6">
        {completed
          ? "Reviewed. You can still change it."
          : `Your weekly review. It's set for ${WEEKDAYS[data.reviewWeekday - 1]}s in Settings.`}
      </p>
      <ol className="mb-8 flex flex-wrap gap-1.5" aria-label="Review steps">
        {REVIEW_STEPS.map((s, i) => (
          <li key={s.id}>
            <button
              type="button"
              aria-current={i === step ? "step" : undefined}
              className="btn aria-[current=step]:border-deep aria-[current=step]:bg-wash px-2.5 py-1 text-sm"
              onClick={() => go(i)}
            >
              <span className="text-muted">{i + 1}</span> {s.label}
            </button>
          </li>
        ))}
      </ol>

      <div
        className="min-h-80"
        onKeyDown={(e) => {
          if (e.key === "Enter" && (e.ctrlKey || e.metaKey) && !last) {
            e.preventDefault();
            go(step + 1);
          }
        }}
      >
        {id === "hours" && (
          <WeekChart week={data.week} today={data.week.days[6]?.date ?? ""} past />
        )}
        {id === "sessions" && <SessionsStep data={data} />}
        {id === "distractions" && <DistractionsStep data={data} />}
        {id === "reflect" && (
          <div className="grid gap-5">
            <label className="grid gap-1.5">
              What helped you go deep this week?
              <textarea
                name="wentWell"
                rows={4}
                className="field"
                value={wentWell}
                onChange={(e) => setWentWell(e.target.value)}
              />
            </label>
            <label className="grid gap-1.5">
              What will you change next week?
              <textarea
                name="toChange"
                rows={4}
                className="field"
                value={toChange}
                onChange={(e) => setToChange(e.target.value)}
              />
            </label>
          </div>
        )}
        {id === "target" && (
          <div className="grid max-w-md gap-3">
            <p>
              This week you logged <strong>{formatMinutes(data.week.totalMinutes)}</strong> against
              a target of {formatMinutes(data.week.targetMinutes)}.
            </p>
            <label className="flex items-center gap-3">
              Next week, aim for
              <input
                name="nextTarget"
                type="number"
                min={0.5}
                max={100}
                step={0.5}
                className="field w-24"
                value={hours}
                onChange={(e) => setHours(Number(e.target.value))}
              />
              hours of deep work
            </label>
            <p className="text-muted text-sm">
              Applies from {shortDate(data.nextWeekStart)} when you complete the review.
            </p>
          </div>
        )}
        {id === "plan" && <PlanStep data={data} />}
      </div>

      <ErrorNote message={error} />
      <div className="border-rule mt-8 flex items-center gap-3 border-t pt-5">
        {step > 0 && (
          <button type="button" className="btn" onClick={() => go(step - 1)}>
            Back
          </button>
        )}
        {last ? (
          <button type="button" className="btn btn-primary" onClick={() => void save(true)}>
            {completed ? "Save review" : "Complete review"}
          </button>
        ) : (
          <button type="button" className="btn btn-primary" onClick={() => go(step + 1)}>
            Next <kbd>Ctrl</kbd> <kbd>Enter</kbd>
          </button>
        )}
      </div>

      {data.history.length > 0 && (
        <details className="mt-12">
          <summary className="text-muted cursor-pointer">Earlier reviews</summary>
          <ul className="mt-3 grid gap-4">
            {data.history.map((r) => (
              <li key={r.id}>
                <p className="font-medium">
                  Week of {shortDate(r.weekStart)}: {formatMinutes(r.loggedMinutes)} of{" "}
                  {formatMinutes(r.targetMinutes)}
                </p>
                {r.wentWell && <p className="text-muted">Helped: {r.wentWell}</p>}
                {r.toChange && <p className="text-muted">Change: {r.toChange}</p>}
              </li>
            ))}
          </ul>
        </details>
      )}
    </Page>
  );
}

function SessionCard({ title, session }: { title: string; session: Session | null }) {
  return (
    <div className="border-rule rounded-md border p-4">
      <h3 className="text-muted mb-1 text-sm">{title}</h3>
      {session ? (
        <>
          <p className="words text-xl">{session.intention}</p>
          <p className="text-muted text-sm">
            {shortDate(session.localDate)} · {formatMinutes(session.loggedMinutes ?? 0)} · quality{" "}
            {session.quality}
          </p>
          {session.accomplished && <p className="mt-2">{session.accomplished}</p>}
        </>
      ) : (
        <p className="text-muted">No logged session to show.</p>
      )}
    </div>
  );
}

function SessionsStep({ data }: { data: ReviewData }) {
  return (
    <div className="grid gap-5">
      <div className="grid grid-cols-2 gap-4" data-testid="best-worst">
        <SessionCard title="Best session" session={data.best} />
        <SessionCard title="Hardest session" session={data.worst} />
      </div>
      <p className="text-muted">
        {data.sessions.length} session{data.sessions.length === 1 ? "" : "s"} this week
        {data.abandoned > 0 && `, ${data.abandoned} abandoned`}
        {data.unlogged > 0 && `, ${data.unlogged} never logged (they count for nothing)`}.
      </p>
    </div>
  );
}

function DistractionsStep({ data }: { data: ReviewData }) {
  const d = data.distractions;
  const max = Math.max(1, ...d.byDay);
  const hours = busiestHours(d.byHour);
  return (
    <div className="grid gap-6">
      <p className="text-lg" data-testid="urges">
        {d.total === 0
          ? "No urges logged this week."
          : `${d.total} urge${d.total === 1 ? "" : "s"} resisted${
              d.perDeepHour != null ? `, ${d.perDeepHour.toFixed(1)} per deep hour` : ""
            }.`}
      </p>
      {d.total > 0 && (
        <>
          <div
            className="grid max-w-md grid-cols-7 items-end gap-2"
            role="list"
            aria-label="Urges per day"
          >
            {d.byDay.map((n, i) => {
              const date = data.week.days[i]?.date ?? "";
              return (
                <div
                  key={date}
                  role="listitem"
                  aria-label={`${shortDate(date)}: ${n}`}
                  className="flex flex-col items-center gap-1"
                >
                  <span className="text-muted text-xs">{n || ""}</span>
                  <div className="flex h-20 w-full items-end">
                    <div
                      className="bg-shallow w-full rounded-t"
                      style={{ height: `${(n / max) * 100}%` }}
                    />
                  </div>
                  <span className="text-muted text-xs">{weekdayShort(date)}</span>
                </div>
              );
            })}
          </div>
          {hours.length > 0 && (
            <p>
              Most urges came around{" "}
              {hours.map((h, i) => (
                <span key={h.hour}>
                  {i > 0 && (i === hours.length - 1 ? " and " : ", ")}
                  {h.hour} ({h.count})
                </span>
              ))}
              .
            </p>
          )}
        </>
      )}
      {data.distractionNotes.length > 0 && (
        <div>
          <h3 className="mb-2 font-medium">From your session logs</h3>
          <ul className="text-muted list-disc pl-5">
            {data.distractionNotes.map((n, i) => (
              <li key={i}>{n}</li>
            ))}
          </ul>
        </div>
      )}
    </div>
  );
}

function PlanStep({ data }: { data: ReviewData }) {
  const total = data.nextWeek.reduce(
    (sum, d) => sum + d.deepBlocks.reduce((s, b) => s + b.endMin - b.startMin, 0),
    0,
  );
  return (
    <div className="grid gap-4">
      <p>
        Deep blocks planned for the week of {shortDate(data.nextWeekStart)}:{" "}
        <strong data-testid="planned-total">{formatMinutes(total)}</strong>
      </p>
      <ul className="divide-rule border-rule divide-y border-y">
        {data.nextWeek.map((day) => (
          <li key={day.date} className="grid grid-cols-[7rem_1fr] gap-4 py-3">
            <span className="text-muted pt-1">{shortDate(day.date)}</span>
            <div className="grid gap-2">
              {[
                ...day.commitments.map((b) => ({ ...b, fixed: true })),
                ...day.deepBlocks.map((b) => ({ ...b, fixed: false })),
              ]
                .sort((a, b) => a.startMin - b.startMin)
                .map((b) =>
                  b.fixed ? (
                    // Fixed time, shown so the deep blocks can be placed around it.
                    <div key={b.id} className="text-muted flex items-center gap-3">
                      <span
                        className="kind-commitment inline-block size-2 rounded-full"
                        aria-hidden
                      />
                      <span data-testid="review-commitment">
                        {clockLabel(b.startMin)}–{clockLabel(b.endMin)} {b.title || "Commitment"}
                      </span>
                    </div>
                  ) : (
                    <div key={b.id} className="flex items-center gap-3">
                      <span className="bg-deep inline-block size-2 rounded-full" aria-hidden />
                      <span>
                        {clockLabel(b.startMin)}–{clockLabel(b.endMin)} {b.title}
                      </span>
                      <button
                        type="button"
                        className="text-muted cursor-pointer text-sm hover:underline"
                        onClick={() => void api.removeBlock(day.date, b.id)}
                      >
                        Remove
                      </button>
                    </div>
                  ),
                )}
              <AddDeepBlock date={day.date} />
            </div>
          </li>
        ))}
      </ul>
    </div>
  );
}

function AddDeepBlock({ date }: { date: string }) {
  const [start, setStart] = useState("09:00");
  const [minutes, setMinutes] = useState(90);
  const [title, setTitle] = useState("");
  const [error, setError] = useState<string>();
  return (
    <form
      className="flex flex-wrap items-center gap-2 text-sm"
      aria-label={`Add a deep block on ${shortDate(date)}`}
      onSubmit={(e) => {
        e.preventDefault();
        const from = parseClock(start, { start: 0, end: 1680 });
        if (from === undefined) return setError("Use a time like 09:00.");
        api.addBlock(date, { kind: "deep", title, startMin: from, endMin: from + minutes }).then(
          () => {
            setTitle("");
            setError(undefined);
          },
          (err: unknown) => setError(errorMessage(err)),
        );
      }}
    >
      <input
        aria-label="Start"
        className="field w-20 py-1"
        value={start}
        onChange={(e) => setStart(e.target.value)}
      />
      <input
        aria-label="Minutes"
        type="number"
        min={15}
        step={15}
        className="field w-20 py-1"
        value={minutes}
        onChange={(e) => setMinutes(Number(e.target.value))}
      />
      <span className="text-muted">min</span>
      <input
        aria-label="Focus"
        className="field w-56 py-1"
        placeholder="What it's for"
        value={title}
        onChange={(e) => setTitle(e.target.value)}
      />
      <button type="submit" className="btn px-2.5 py-1">
        Add
      </button>
      {error && <span className="text-alert">{error}</span>}
    </form>
  );
}
