export const REVIEW_STEPS = [
  { id: "hours", label: "Hours" },
  { id: "sessions", label: "Sessions" },
  { id: "distractions", label: "Distractions" },
  { id: "reflect", label: "Reflect" },
  { id: "target", label: "Next target" },
  { id: "plan", label: "Plan deep blocks" },
] as const;

/** Hours with any urges, busiest first, as "09:00" labels. */
export function busiestHours(byHour: number[], limit = 3): { hour: string; count: number }[] {
  return byHour
    .map((count, h) => ({ hour: `${String(h).padStart(2, "0")}:00`, count }))
    .filter((x) => x.count > 0)
    .sort((a, b) => b.count - a.count || a.hour.localeCompare(b.hour))
    .slice(0, limit);
}

/** Round a target in minutes to the nearest half hour, in hours. */
export const targetHours = (minutes: number) => Math.round((minutes / 60) * 2) / 2;
