import { useCallback, useEffect, useRef, useState } from "react";
import { errorMessage } from "./errors";

/** Load data from the backend; `reload` refetches while keeping the previous value on screen. */
export function useQuery<T>(load: () => Promise<T>) {
  const [data, setData] = useState<T>();
  const [error, setError] = useState<string>();
  const loader = useRef(load);
  const generation = useRef(0);

  const reload = useCallback(() => {
    const mine = ++generation.current;
    loader.current().then(
      (value) => {
        if (mine !== generation.current) return;
        setData(value);
        setError(undefined);
      },
      (e: unknown) => {
        if (mine === generation.current) setError(errorMessage(e));
      },
    );
  }, []);

  useEffect(() => {
    loader.current = load;
  });
  useEffect(reload, [reload]);

  return { data, error, reload, setData };
}
