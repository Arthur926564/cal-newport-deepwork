// Sentences for the timetable import (D29). Pure, so they are tested without the app.
import type { Change } from "../bindings/Change";
import type { Group } from "../bindings/Group";
import type { Skipped } from "../bindings/Skipped";
import { WEEKDAYS } from "./dates";
import { clockLabel } from "./timeline";

const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

/** "Mon 09:15–11:00 Algorithms · BC 01 ×13". */
export function groupLabel(g: Group): string {
  const day = (WEEKDAYS[g.weekday - 1] ?? "").slice(0, 3);
  const times = `${clockLabel(g.startMin)}–${clockLabel(g.endMin)}`;
  return `${day} ${times} ${g.title}${g.count > 1 ? ` ×${g.count}` : ""}`;
}

/** "Left out: 2 all-day events and 1 cancelled event." Empty when nothing was. */
export function skippedSentence(s: Skipped): string {
  const parts = [
    s.allDay > 0 && plural(s.allDay, "all-day event"),
    s.cancelled > 0 && plural(s.cancelled, "cancelled event"),
    s.noLength > 0 && plural(s.noLength, "event with no length", "events with no length"),
    s.tooLong > 0 &&
      plural(
        s.tooLong,
        "event that runs past the end of your day",
        "events that run past the end of your day",
      ),
    s.unreadable > 0 &&
      plural(s.unreadable, "event Cloister can't read", "events Cloister can't read"),
  ].filter((p): p is string => typeof p === "string");
  if (parts.length === 0) return "";
  const list =
    parts.length === 1 ? parts[0] : `${parts.slice(0, -1).join(", ")} and ${parts.at(-1)}`;
  return `Left out: ${list}.`;
}

/** "From today on: 3 added, 1 removed, 2 moved or renamed." */
export function changeSentence(c: Change): string {
  if (c.added + c.removed + c.changed === 0) return "Nothing changes from today on.";
  const parts = [
    c.added > 0 && `${c.added} added`,
    c.removed > 0 && `${c.removed} removed`,
    c.changed > 0 && `${c.changed} moved or renamed`,
  ].filter((p): p is string => typeof p === "string");
  return `From today on: ${parts.join(", ")}.`;
}
