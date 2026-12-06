import type { OpenSession } from "../bindings/OpenSession";

/** Focus so far, extrapolated from the backend snapshot without another round trip. */
export function liveFocusedMs(open: OpenSession, nowMs: number): number {
  const running = open.session.status === "running";
  return open.focusedMs + (running ? Math.max(0, nowMs - open.asOf) : 0);
}

/** Positive while time remains; negative once the planned length is exceeded. */
export function remainingMs(open: OpenSession, nowMs: number): number {
  return open.session.plannedMinutes * 60_000 - liveFocusedMs(open, nowMs);
}

/** "mm:ss" or "h:mm:ss"; overtime is shown as "+mm:ss". Remaining time rounds up. */
export function formatClock(ms: number): string {
  const rounded = ms > 0 ? ms + 999 : ms;
  const secs = Math.floor(Math.abs(rounded) / 1000);
  const [h, m, s] = [Math.floor(secs / 3600), Math.floor(secs / 60) % 60, secs % 60];
  const pad = (n: number) => String(n).padStart(2, "0");
  const body = h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
  return ms < 0 ? `+${body}` : body;
}

/** "1 h 25 min", "40 min", "0 min". */
export function formatMinutes(minutes: number): string {
  const h = Math.floor(minutes / 60);
  const m = Math.round(minutes % 60);
  if (h === 0) return `${m} min`;
  return m === 0 ? `${h} h` : `${h} h ${m} min`;
}

/**
 * Minutes only, for the mini window: 42 left, 1 left in the last minute, then "up" for the
 * first minute past the planned length and 3 over after that.
 */
export function minutesLeft(ms: number): { minutes: number; state: "left" | "up" | "over" } {
  if (ms > 0) return { minutes: Math.ceil(ms / 60_000), state: "left" };
  const over = Math.floor(-ms / 60_000);
  return over === 0 ? { minutes: 0, state: "up" } : { minutes: over, state: "over" };
}

/** How far into the planned length the session is, 0 to 1 (overtime stays at 1). */
export function sessionProgress(open: OpenSession, nowMs: number): number {
  const planned = open.session.plannedMinutes * 60_000;
  if (planned <= 0) return 1;
  return Math.min(1, Math.max(0, liveFocusedMs(open, nowMs) / planned));
}

export const SESSION_PRESETS = [25, 50, 90, 120] as const;
