// Seed logged sessions straight into a test database (schema created by a first launch).
import { randomUUID } from "node:crypto";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";

const DAY = 86_400_000;
const iso = (ms) => new Date(ms).toISOString().slice(0, 10);

/** The app's "today": local date, with the day starting at 04:00. */
export function appToday(now = Date.now()) {
  const d = new Date(now - 4 * 3_600_000);
  return Date.UTC(d.getFullYear(), d.getMonth(), d.getDate());
}

/** Monday of the week containing `dayMs` (UTC midnight). */
export const monday = (dayMs) => dayMs - ((new Date(dayMs).getUTCDay() + 6) % 7) * DAY;

/** `days` maps a UTC-midnight day to logged minutes. Returns nothing; writes rows. */
export function seedSessions(dataDir, days) {
  const db = new DatabaseSync(join(dataDir, "deepwork.db"));
  const insert =
    db.prepare(`INSERT INTO sessions (id, created_at, updated_at, deleted_at, intention,
    location, rules, planned_minutes, local_date, started_at, ended_at, status, last_seen_at,
    interrupted, end_notified_at, focused_ms, logged_at, logged_minutes, quality, accomplished,
    distraction_notes, plan_block_key) VALUES (?, ?, ?, NULL, ?, '', '', ?, ?, ?, ?, 'completed', ?, 0, NULL, ?, ?, ?, 4, '', '', NULL)`);
  for (const [day, minutes] of days) {
    const start = day + 9 * 3_600_000;
    const end = start + minutes * 60_000;
    insert.run(
      randomUUID(),
      start,
      end,
      "Seeded work",
      minutes,
      iso(day),
      start,
      end,
      end,
      minutes * 60_000,
      end,
      minutes,
    );
  }
  db.close();
}
