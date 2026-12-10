import { useEffect, useRef, useState } from "react";
import type { BlockEntry } from "../bindings/BlockEntry";
import type { EntryKind } from "../bindings/EntryKind";
import type { InternetSchedule } from "../bindings/InternetSchedule";
import { ErrorNote, Page } from "../components/Page";
import { api } from "../lib/api";
import { helperSentence, statusSentence } from "../lib/blocking";
import { errorMessage } from "../lib/errors";
import { useChanged } from "../lib/useChanged";
import { useQuery } from "../lib/useQuery";

const DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

export function BlockingView() {
  const status = useQuery(api.blockingStatus);
  const list = useQuery(api.blocklist);
  const settings = useQuery(api.getSettings);
  useChanged(["blocking"], list.reload);
  useChanged(["settings"], settings.reload);

  // The engine re-evaluates every second; follow it.
  const reloadStatus = status.reload;
  useEffect(() => {
    const id = setInterval(reloadStatus, 1500);
    return () => clearInterval(id);
  }, [reloadStatus]);

  const e = status.data;
  return (
    <Page title="Blocking">
      {e && (
        <section aria-label="Blocking status" className="mb-10" data-testid="blocking-status">
          <p
            className={`text-2xl leading-snug font-light ${e.plan.decision.active ? "" : "text-muted"}`}
          >
            {statusSentence(e)}
          </p>
          <p className="text-muted mt-2" data-testid="helper">
            {helperSentence(e)}
          </p>
          {e.helper === "notInstalled" && <InstallHelp />}
          {e.helper === "off" && <TurnOnHelper />}
          {e.stopped.length > 0 && (
            <p className="text-muted mt-2 text-sm">
              {e.helper === "dryRun" ? "Would have closed" : "Recently closed"}:{" "}
              {[...new Set(e.stopped.map((s) => s.app))].join(", ")}
            </p>
          )}
        </section>
      )}
      <ErrorNote message={list.error} />
      <div className="grid grid-cols-2 gap-10">
        <EntryList
          kind="site"
          title="Sites"
          hint="reddit.com also covers www. and m. versions."
          placeholder="youtube.com"
          entries={(list.data ?? []).filter((x) => x.kind === "site")}
        />
        <EntryList
          kind="app"
          title="Apps"
          hint={
            <>
              The program name, as <code>ps</code> shows it: discord, slack, telegram-desktop.
            </>
          }
          placeholder="discord"
          entries={(list.data ?? []).filter((x) => x.kind === "app")}
        />
      </div>
      {settings.data && (
        <ScheduleEditor
          key={JSON.stringify(settings.data.internetBlocks)}
          initial={settings.data.internetBlocks}
          onSave={(internetBlocks) =>
            api.saveSettings({ ...settings.data!, internetBlocks }).then((r) => r.settings)
          }
        />
      )}
    </Page>
  );
}

const ENABLE_COMMAND = "sudo systemctl enable --now cloister-blockd@$(id -u).service";
const LOG_COMMAND = "journalctl -u cloister-blockd@$(id -u).service";

type TurnOn =
  | { phase: "idle" }
  | { phase: "waiting" }
  | { phase: "starting" }
  // `hint` and `command`: what to try next.
  | { phase: "failed"; reason: string; hint: string; command: string };

/** The helper is installed but off: one click, and the system asks for the password. */
function TurnOnHelper() {
  const [state, setState] = useState<TurnOn>({ phase: "idle" });
  // This view unmounts once the helper connects (the status poll sees it); still here 10 s
  // after systemctl succeeded means the helper was turned on but isn't answering.
  const timer = useRef<number>(undefined);
  const mounted = useRef(true);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
      window.clearTimeout(timer.current);
    };
  }, []);

  async function turnOn() {
    setState({ phase: "waiting" });
    try {
      await api.helperEnable();
      if (!mounted.current) return;
      setState({ phase: "starting" });
      timer.current = window.setTimeout(
        () =>
          setState({
            phase: "failed",
            reason: "The helper was turned on but isn't answering.",
            hint: "Its log says why:",
            command: LOG_COMMAND,
          }),
        10_000,
      );
    } catch (err) {
      if (!mounted.current) return;
      setState({
        phase: "failed",
        reason: errorMessage(err),
        hint: "You can turn it on from a terminal instead:",
        command: ENABLE_COMMAND,
      });
    }
  }

  return (
    <div className="mt-4 max-w-xl" data-testid="turn-on-helper">
      <div className="flex items-center gap-3">
        <button
          type="button"
          className="btn btn-primary"
          disabled={state.phase === "waiting" || state.phase === "starting"}
          onClick={() => void turnOn()}
        >
          Turn on site blocking
        </button>
        {state.phase === "waiting" && (
          <span role="status" className="text-muted text-sm">
            Waiting for the password…
          </span>
        )}
        {state.phase === "starting" && (
          <span role="status" className="text-muted text-sm">
            Starting the helper…
          </span>
        )}
      </div>
      <p className="text-muted mt-2 text-sm">
        Your system will ask for an administrator's password, perhaps twice. Cloister then blocks
        only the sites on your list, only when it should, and the block lifts by itself if Cloister
        stops.
      </p>
      {state.phase === "failed" && (
        <div className="mt-3" role="alert">
          <p className="text-alert text-sm">{state.reason}</p>
          <p className="text-muted mt-1 text-sm">{state.hint}</p>
          <CommandBox command={state.command} />
        </div>
      )}
    </div>
  );
}

/** A command, selectable, with a Copy button (selects it if the clipboard is refused). */
function CommandBox({ command }: { command: string }) {
  const pre = useRef<HTMLPreElement>(null);
  const [note, setNote] = useState("");
  async function copy() {
    try {
      await navigator.clipboard.writeText(command);
      setNote("Copied.");
    } catch {
      const range = document.createRange();
      if (pre.current) range.selectNodeContents(pre.current);
      const selection = window.getSelection();
      selection?.removeAllRanges();
      selection?.addRange(range);
      setNote("Selected: press Ctrl+C.");
    }
  }
  return (
    <div className="mt-2 flex items-start gap-2">
      <pre
        ref={pre}
        className="bg-sheet border-rule flex-1 overflow-x-auto rounded-md border p-3 text-xs select-all"
      >
        {command}
      </pre>
      <button type="button" className="btn px-2.5 py-1 text-sm" onClick={() => void copy()}>
        Copy
      </button>
      {note && (
        <span role="status" className="text-muted self-center text-sm">
          {note}
        </span>
      )}
    </div>
  );
}

function InstallHelp() {
  return (
    <details className="mt-3">
      <summary className="text-muted cursor-pointer text-sm">How to install the helper</summary>
      <pre className="bg-sheet border-rule mt-2 overflow-x-auto rounded-md border p-3 text-xs select-text">
        {ENABLE_COMMAND}
      </pre>
      <p className="text-muted mt-2 text-sm">
        The Arch, .deb and .rpm packages include the helper: this one command turns it on. It only
        edits its own section of /etc/hosts and drops it whenever this app stops renewing it. Built
        from source or running the AppImage? See packaging/README-blockd.md.
      </p>
    </details>
  );
}

function EntryList({
  kind,
  title,
  hint,
  placeholder,
  entries,
}: {
  kind: EntryKind;
  title: string;
  hint: React.ReactNode;
  placeholder: string;
  entries: BlockEntry[];
}) {
  const [value, setValue] = useState("");
  const [error, setError] = useState<string>();
  const run = (p: Promise<unknown>) =>
    p.then(
      () => setError(undefined),
      (err: unknown) => setError(errorMessage(err)),
    );
  return (
    <section aria-label={title}>
      <h2 className="mb-1">{title}</h2>
      <p className="text-muted mb-3 text-sm">{hint}</p>
      <form
        className="mb-3 flex gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          run(api.addBlockEntry(kind, value).then(() => setValue("")));
        }}
      >
        <input
          name={`add-${kind}`}
          className="field"
          placeholder={placeholder}
          value={value}
          onChange={(e) => setValue(e.target.value)}
        />
        <button type="submit" className="btn">
          Add
        </button>
      </form>
      <ErrorNote message={error} />
      {entries.length === 0 ? (
        <p className="text-muted text-sm">Nothing on the list yet.</p>
      ) : (
        <ul className="divide-rule border-rule divide-y border-y" data-testid={`list-${kind}`}>
          {entries.map((x) => (
            <li key={x.id} className="flex items-center gap-3 py-2">
              <input
                type="checkbox"
                className="accent-deep size-4"
                aria-label={`Block ${x.value}`}
                checked={x.enabled}
                onChange={(e) => run(api.setBlockEntryEnabled(x.id, e.target.checked))}
              />
              <span className={`flex-1 ${x.enabled ? "" : "text-muted line-through"}`}>
                {x.value}
              </span>
              <button
                type="button"
                className="text-muted cursor-pointer text-sm hover:underline"
                onClick={() => run(api.removeBlockEntry(x.id))}
              >
                Remove
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

function ScheduleEditor({
  initial,
  onSave,
}: {
  initial: InternetSchedule;
  onSave: (s: InternetSchedule) => Promise<unknown>;
}) {
  const [draft, setDraft] = useState(initial);
  const [status, setStatus] = useState<{ ok: boolean; text: string }>();
  const set = (patch: Partial<InternetSchedule>) => {
    setDraft({ ...draft, ...patch });
    setStatus(undefined);
  };
  return (
    <form
      aria-label="Internet blocks"
      className="border-rule mt-12 grid gap-5 border-t pt-8"
      onSubmit={(e) => {
        e.preventDefault();
        onSave(draft).then(
          () => setStatus({ ok: true, text: "Schedule saved" }),
          (err: unknown) => setStatus({ ok: false, text: errorMessage(err) }),
        );
      }}
    >
      <div>
        <h2>Internet blocks</h2>
        <p className="text-muted mt-1 max-w-xl text-sm">
          Decide in advance when you'll allow yourself online distractions. Outside those windows,
          during the hours below, the blocklist applies. It stops after your shutdown.
        </p>
      </div>
      <label className="flex items-center gap-3">
        <input
          type="checkbox"
          name="scheduleEnabled"
          className="accent-deep size-4"
          checked={draft.enabled}
          onChange={(e) => set({ enabled: e.target.checked })}
        />
        Use scheduled internet blocks
      </label>
      <fieldset className="flex flex-wrap gap-1.5" disabled={!draft.enabled}>
        <legend className="mb-2 text-sm">On</legend>
        {DAYS.map((d, i) => {
          const n = i + 1;
          const on = draft.days.includes(n);
          return (
            <button
              key={d}
              type="button"
              aria-pressed={on}
              className="btn aria-pressed:border-deep aria-pressed:bg-wash px-2.5 py-1 text-sm"
              onClick={() =>
                set({ days: on ? draft.days.filter((x) => x !== n) : [...draft.days, n].sort() })
              }
            >
              {d}
            </button>
          );
        })}
      </fieldset>
      <fieldset className="flex items-center gap-2" disabled={!draft.enabled}>
        <legend className="mb-2 text-sm">Between</legend>
        <input
          aria-label="From"
          name="scheduleFrom"
          className="field w-24"
          value={draft.from}
          onChange={(e) => set({ from: e.target.value })}
        />
        <span className="text-muted">and</span>
        <input
          aria-label="To"
          name="scheduleTo"
          className="field w-24"
          value={draft.to}
          onChange={(e) => set({ to: e.target.value })}
        />
      </fieldset>
      <fieldset className="grid gap-2" disabled={!draft.enabled}>
        <legend className="mb-2 text-sm">Internet windows</legend>
        {draft.allowed.map((w, i) => (
          <div key={i} className="flex items-center gap-2">
            <input
              aria-label="Window start"
              name={`window-${i}-start`}
              className="field w-24"
              value={w.start}
              onChange={(e) =>
                set({
                  allowed: draft.allowed.map((x, j) =>
                    j === i ? { ...x, start: e.target.value } : x,
                  ),
                })
              }
            />
            <span className="text-muted">to</span>
            <input
              aria-label="Window end"
              name={`window-${i}-end`}
              className="field w-24"
              value={w.end}
              onChange={(e) =>
                set({
                  allowed: draft.allowed.map((x, j) =>
                    j === i ? { ...x, end: e.target.value } : x,
                  ),
                })
              }
            />
            <button
              type="button"
              className="text-muted cursor-pointer text-sm hover:underline"
              onClick={() => set({ allowed: draft.allowed.filter((_, j) => j !== i) })}
            >
              Remove
            </button>
          </div>
        ))}
        <div>
          <button
            type="button"
            className="btn px-2.5 py-1 text-sm"
            onClick={() => set({ allowed: [...draft.allowed, { start: "15:00", end: "15:15" }] })}
          >
            Add window
          </button>
        </div>
      </fieldset>
      <div className="flex items-center gap-4">
        <button type="submit" className="btn btn-primary">
          Save schedule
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
