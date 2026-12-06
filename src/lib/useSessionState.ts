import { useCallback, useEffect, useState } from "react";
import type { EndedSession } from "../bindings/EndedSession";
import type { OpenSession } from "../bindings/OpenSession";
import { api } from "./api";
import { errorMessage } from "./errors";
import { useChanged } from "./useChanged";

export interface SessionState {
  loaded: boolean;
  open: OpenSession | null;
  awaitingLog: EndedSession[];
  error?: string;
  reload: () => void;
}

/** The open session and sessions waiting for a log, kept in sync with the backend. */
export function useSessionState(): SessionState {
  const [state, setState] = useState<Omit<SessionState, "reload">>({
    loaded: false,
    open: null,
    awaitingLog: [],
  });

  const reload = useCallback(() => {
    Promise.all([api.currentSession(), api.awaitingLog()]).then(
      ([open, awaitingLog]) =>
        setState({
          loaded: true,
          // Extrapolate from when the snapshot arrived, by this clock, so the countdown never
          // depends on the backend and the webview agreeing on the time.
          open: open && { ...open, asOf: Date.now() },
          awaitingLog,
        }),
      (e: unknown) => setState((s) => ({ ...s, error: errorMessage(e) })),
    );
  }, []);

  useEffect(reload, [reload]);
  useChanged(["sessions"], reload);

  return { ...state, reload };
}
