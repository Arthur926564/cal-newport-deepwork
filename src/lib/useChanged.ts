import { useEffect, useRef } from "react";
import { api, type ChangeTopic } from "./api";

/** Run `handler` whenever the backend reports a change on one of `topics`. */
export function useChanged(topics: ChangeTopic[], handler: (topic: ChangeTopic) => void) {
  const latest = useRef(handler);
  const key = topics.join(",");
  useEffect(() => {
    latest.current = handler;
  });
  useEffect(() => {
    const wanted = key.split(",");
    return api.onChanged((topic) => {
      if (wanted.includes(topic)) latest.current(topic);
    });
  }, [key]);
}
