import { useCallback, useEffect, useRef, useState } from "react";
import type { DayPlan } from "../bindings/DayPlan";
import type { Draft } from "../bindings/Draft";
import type { PlanBlock } from "../bindings/PlanBlock";
import { api } from "./api";
import { errorMessage } from "./errors";
import { useChanged } from "./useChanged";

export const blockRef = (b: { id?: string | null; key?: string | null }) => b.id ?? b.key ?? "";

export const toDraft = (b: PlanBlock): Draft => ({
  id: b.id,
  key: b.key,
  kind: b.kind,
  title: b.title,
  startMin: b.startMin,
  endMin: b.endMin,
});

/**
 * A day's plan with optimistic edits: the screen updates first, the backend confirms.
 * Saves are serialised and always send the latest state; reloads that arrive while a
 * save is pending are ignored so they cannot undo newer edits.
 */
export function usePlan(date: string | undefined, revision: number | undefined) {
  const [plan, setPlan] = useState<DayPlan>();
  const [drafts, setDrafts] = useState<Draft[]>([]);
  const [error, setError] = useState<string>();
  const pending = useRef<{ date: string; blocks: Draft[] }>(undefined);
  const saving = useRef(false);

  const reload = useCallback(() => {
    api.loadPlan(date, revision).then(
      (p) => {
        if (saving.current || pending.current) return;
        setPlan(p);
        setDrafts(p.blocks.map(toDraft));
      },
      (e: unknown) => setError(errorMessage(e)),
    );
  }, [date, revision]);

  useEffect(reload, [reload]);
  useChanged(["plan", "sessions", "settings"], reload);

  const flush = useCallback(async () => {
    if (saving.current) return;
    saving.current = true;
    try {
      for (let next = pending.current; next; next = pending.current) {
        pending.current = undefined;
        await api.savePlan(next.date, next.blocks);
      }
    } catch (e: unknown) {
      pending.current = undefined;
      setError(errorMessage(e));
    } finally {
      saving.current = false;
    }
    reload();
  }, [reload]);

  const commit = useCallback(
    (next: Draft[]) => {
      if (!plan) return;
      setDrafts(next);
      setError(undefined);
      pending.current = { date: plan.date, blocks: next };
      void flush();
    },
    [plan, flush],
  );

  return { plan, drafts, error, setError, commit, reload };
}
