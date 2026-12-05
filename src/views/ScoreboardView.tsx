import { useState } from "react";
import { ErrorNote, Page } from "../components/Page";
import { Heatmap } from "../components/scoreboard/Heatmap";
import { WeekChart } from "../components/scoreboard/WeekChart";
import { api } from "../lib/api";
import { errorMessage } from "../lib/errors";
import { formatMinutes } from "../lib/session";
import { useChanged } from "../lib/useChanged";
import { useQuery } from "../lib/useQuery";

export function ScoreboardView() {
  const board = useQuery(api.scoreboard);
  useChanged(["sessions", "scoreboard", "settings"], board.reload);
  const s = board.data;

  return (
    <Page title="Scoreboard">
      <ErrorNote message={board.error} />
      {s && (
        <div className="grid gap-12">
          <GoalEditor statement={s.goal?.statement ?? ""} />

          <section aria-labelledby="week-heading">
            <div className="mb-4 flex items-baseline justify-between">
              <h2 id="week-heading">This week</h2>
              <TargetEditor minutes={s.thisWeek.targetMinutes} isDefault={s.targetIsDefault} />
            </div>
            <WeekChart week={s.thisWeek} today={s.today} />
          </section>

          <dl className="border-rule grid grid-cols-3 border-y py-5">
            <Stat label="Today" value={formatMinutes(s.todayMinutes)} />
            <Stat label="Weeks on target in a row" value={String(s.streakWeeks)} testId="streak" />
            <Stat
              label="Last week"
              value={`${formatMinutes(s.lastWeek.totalMinutes)} of ${formatMinutes(s.lastWeek.targetMinutes)}`}
            />
          </dl>

          <section aria-labelledby="heatmap-heading">
            <h2 id="heatmap-heading" className="mb-4">
              Last 12 weeks
            </h2>
            <Heatmap weeks={s.heatmap} />
          </section>
        </div>
      )}
    </Page>
  );
}

function Stat({ label, value, testId }: { label: string; value: string; testId?: string }) {
  return (
    <div>
      <dt className="text-muted text-sm">{label}</dt>
      <dd className="mt-1 text-xl" data-testid={testId}>
        {value}
      </dd>
    </div>
  );
}

function GoalEditor({ statement }: { statement: string }) {
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(statement);
  const [error, setError] = useState<string>();

  if (!editing && statement) {
    return (
      <section aria-label="Wildly important goal">
        <p className="text-muted mb-1 text-sm">The one goal all this deep work serves</p>
        <p className="words text-4xl leading-tight" data-testid="goal">
          {statement}
        </p>
        <button
          type="button"
          className="text-muted mt-2 cursor-pointer text-sm underline-offset-2 hover:underline"
          onClick={() => {
            setDraft(statement);
            setEditing(true);
          }}
        >
          Change goal
        </button>
      </section>
    );
  }

  return (
    <form
      aria-label="Set your goal"
      className="grid gap-2"
      onSubmit={(e) => {
        e.preventDefault();
        api.setGoal(draft).then(
          () => setEditing(false),
          (err: unknown) => setError(errorMessage(err)),
        );
      }}
    >
      <label className="grid gap-1.5">
        <span className="font-medium">
          {statement ? "Your new goal" : "What is the one goal your deep work serves?"}
        </span>
        <input
          name="goal"
          className="field words text-xl"
          placeholder="Submit the thesis draft by March"
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
        />
      </label>
      {statement && <p className="text-muted text-sm">The current goal is kept in your history.</p>}
      <ErrorNote message={error} />
      <div className="flex gap-2">
        <button type="submit" className="btn btn-primary">
          Save goal
        </button>
        {statement && (
          <button type="button" className="btn" onClick={() => setEditing(false)}>
            Cancel
          </button>
        )}
      </div>
    </form>
  );
}

function TargetEditor({ minutes, isDefault }: { minutes: number; isDefault: boolean }) {
  const [editing, setEditing] = useState(false);
  const [hours, setHours] = useState(minutes / 60);
  const [error, setError] = useState<string>();

  if (!editing) {
    return (
      <button
        type="button"
        className="text-muted cursor-pointer text-sm underline-offset-2 hover:underline"
        onClick={() => {
          setHours(minutes / 60);
          setEditing(true);
        }}
      >
        {isDefault ? "Set your weekly target" : "Change target"}
      </button>
    );
  }

  return (
    <form
      aria-label="Weekly target"
      className="flex items-center gap-2"
      onSubmit={(e) => {
        e.preventDefault();
        api.setTarget(Math.round(hours * 60)).then(
          () => setEditing(false),
          (err: unknown) => setError(errorMessage(err)),
        );
      }}
    >
      <input
        name="targetHours"
        type="number"
        step={0.5}
        min={0.5}
        max={100}
        className="field w-20 py-1"
        value={hours}
        onChange={(e) => setHours(Number(e.target.value))}
      />
      <span className="text-muted">hours from this week on</span>
      <button type="submit" className="btn py-1">
        Save
      </button>
      {error && <span className="text-alert text-sm">{error}</span>}
    </form>
  );
}
