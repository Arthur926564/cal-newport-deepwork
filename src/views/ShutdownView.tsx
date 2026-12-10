import { useState } from "react";
import type { ShutdownState } from "../bindings/ShutdownState";
import { ErrorNote, Page } from "../components/Page";
import { api } from "../lib/api";
import { errorMessage } from "../lib/errors";
import { KIND_LABEL, clockLabel } from "../lib/timeline";

export function ShutdownView({
  state,
  onOpenPlan,
}: {
  state: ShutdownState | undefined;
  onOpenPlan: (date: string) => void;
}) {
  const [editing, setEditing] = useState(false);
  const [error, setError] = useState<string>();
  if (!state) return null;
  const run = (p: Promise<unknown>) =>
    p.then(
      () => setError(undefined),
      (e: unknown) => setError(errorMessage(e)),
    );
  const left = state.items.length - state.checked.length;

  return (
    <Page
      title="Shutdown"
      actions={
        !editing && (
          <button
            type="button"
            className="text-muted cursor-pointer text-sm hover:underline"
            onClick={() => setEditing(true)}
          >
            Edit checklist
          </button>
        )
      }
    >
      {editing ? (
        <ChecklistEditor state={state} onDone={() => setEditing(false)} />
      ) : (
        <form
          aria-label="Shutdown ritual"
          onSubmit={(e) => {
            e.preventDefault();
            run(api.shutdownComplete());
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
              e.preventDefault();
              run(api.shutdownComplete());
            }
          }}
        >
          <ul className="grid gap-1">
            {state.items.map((item) => {
              const checked = state.checked.includes(item.id);
              return (
                <li key={item.id}>
                  <label className="hover:bg-wash/60 flex cursor-pointer items-center gap-3 rounded-md px-2 py-2 transition-colors duration-150">
                    <input
                      type="checkbox"
                      className="accent-deep size-4"
                      checked={checked}
                      onChange={(e) => run(api.shutdownCheck(item.id, e.target.checked))}
                    />
                    <span
                      className={`decoration-muted transition-colors duration-200 ${checked ? "text-muted line-through" : ""}`}
                    >
                      {item.text}
                    </span>
                  </label>
                </li>
              );
            })}
          </ul>
          {state.items.length === 0 && (
            <p className="text-muted">
              Your checklist is empty. Add the steps that close your day.
            </p>
          )}

          <section className="border-rule mt-8 border-t pt-6" aria-labelledby="tomorrow-heading">
            <div className="flex items-baseline justify-between">
              <h2 id="tomorrow-heading">Tomorrow</h2>
              <button
                type="button"
                className="text-muted cursor-pointer text-sm hover:underline"
                onClick={() => onOpenPlan(state.tomorrowDate)}
              >
                Open in the planner
              </button>
            </div>
            <TomorrowList state={state} />
          </section>

          <ErrorNote message={error} />
          <div className="mt-8 flex items-center gap-4">
            <button type="submit" className="btn btn-primary">
              Shutdown complete
            </button>
            <span className="text-muted text-sm">
              {left > 0 ? `${left} step${left === 1 ? "" : "s"} unticked · ` : ""}
              <kbd>Ctrl</kbd> <kbd>Enter</kbd>
            </span>
          </div>
        </form>
      )}
    </Page>
  );
}

function TomorrowList({ state }: { state: ShutdownState }) {
  if (state.tomorrow.length === 0) {
    return <p className="text-muted mt-2">Nothing planned yet.</p>;
  }
  return (
    <ul className="mt-2 grid gap-1" data-testid="tomorrow">
      {state.tomorrow.map((b, i) => (
        // A weekly copy and an imported event may share a time and a title.
        <li key={`${i}-${b.startMin}-${b.title}`} className="grid grid-cols-[7rem_1fr_auto] gap-3">
          <span className="text-muted">
            {clockLabel(b.startMin)}–{clockLabel(b.endMin)}
          </span>
          <span>{b.title || "Untitled"}</span>
          <span className="text-muted text-sm">{KIND_LABEL[b.kind]}</span>
        </li>
      ))}
    </ul>
  );
}

function ChecklistEditor({ state, onDone }: { state: ShutdownState; onDone: () => void }) {
  const [items, setItems] = useState(
    state.items.map((i) => ({ id: i.id as string | undefined, text: i.text })),
  );
  const [error, setError] = useState<string>();
  const move = (i: number, by: number) => {
    const next = [...items];
    const [item] = next.splice(i, 1);
    if (item) next.splice(i + by, 0, item);
    setItems(next);
  };

  return (
    <form
      aria-label="Edit checklist"
      className="grid gap-3"
      onSubmit={(e) => {
        e.preventDefault();
        api.shutdownSetItems(items).then(onDone, (err: unknown) => setError(errorMessage(err)));
      }}
    >
      {items.map((item, i) => (
        <div key={item.id ?? `new-${i}`} className="flex items-center gap-2">
          <input
            className="field"
            name={`item-${i}`}
            value={item.text}
            onChange={(e) =>
              setItems(items.map((x, j) => (j === i ? { ...x, text: e.target.value } : x)))
            }
          />
          <button
            type="button"
            className="btn px-2 py-1"
            aria-label="Move up"
            disabled={i === 0}
            onClick={() => move(i, -1)}
          >
            ↑
          </button>
          <button
            type="button"
            className="btn px-2 py-1"
            aria-label="Move down"
            disabled={i === items.length - 1}
            onClick={() => move(i, 1)}
          >
            ↓
          </button>
          <button
            type="button"
            className="btn btn-danger px-2 py-1"
            aria-label="Remove"
            onClick={() => setItems(items.filter((_, j) => j !== i))}
          >
            ×
          </button>
        </div>
      ))}
      <div>
        <button
          type="button"
          className="btn"
          onClick={() => setItems([...items, { id: undefined, text: "" }])}
        >
          Add step
        </button>
      </div>
      <ErrorNote message={error} />
      <div className="flex gap-2">
        <button type="submit" className="btn btn-primary">
          Save checklist
        </button>
        <button type="button" className="btn" onClick={onDone}>
          Cancel
        </button>
      </div>
    </form>
  );
}
