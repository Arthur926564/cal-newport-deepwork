import { useCallback, useEffect, useState } from "react";
import type { ShutdownState } from "../bindings/ShutdownState";
import { api } from "./api";
import { useChanged } from "./useChanged";

/** Today's shutdown state; rechecked every minute so the calm state lifts in the morning. */
export function useShutdown() {
  const [state, setState] = useState<ShutdownState>();
  const reload = useCallback(() => {
    api.shutdownState().then(setState, () => undefined);
  }, []);
  useEffect(() => {
    reload();
    const id = setInterval(reload, 60_000);
    return () => clearInterval(id);
  }, [reload]);
  useChanged(["shutdown", "plan", "settings"], reload);
  return { state, reload };
}
