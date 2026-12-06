// Seed rows straight into a test database (schema created by a first launch).
import { randomUUID } from "node:crypto";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";

const DAY = 86_400_000;
const iso = (ms) => new Date(ms).toISOString().slice(0, 10);

/** The app's "today" as UTC midnight: local date, with the day starting at 04:00. */
export function appToday(now = Date.now()) {
  const d = new Date(now - 4 * 3_600_000);
  return Date.UTC(d.getFullYear(), d.getMonth(), d.getDate());
}

/** Monday of the week containing `dayMs` (UTC midnight). */
export const monday = (dayMs) => dayMs - ((new Date(dayMs).getUTCDay() + 6) % 7) * DAY;

/**
 * Logged, completed sessions. `days` maps a UTC-midnight day to logged minutes, or is a list
 * of `{ day, minutes, quality, intention, notes }`.
 */
export function seedSessions(dataDir, days) {
  const db = new DatabaseSync(join(dataDir, "deepwork.db"));
  const insert = db.prepare(`INSERT INTO sessions (id, created_at, updated_at, deleted_at,
    intention, location, rules, planned_minutes, local_date, started_at, ended_at, status,
    last_seen_at, interrupted, end_notified_at, focused_ms, logged_at, logged_minutes, quality,
    accomplished, distraction_notes, plan_block_key)
    VALUES (?, ?, ?, NULL, ?, '', '', ?, ?, ?, ?, 'completed', ?, 0, NULL, ?, ?, ?, ?, '', ?, NULL)`);
  const rows = days instanceof Map ? [...days].map(([day, minutes]) => ({ day, minutes })) : days;
  for (const { day, minutes, quality = 4, intention = "Seeded work", notes = "" } of rows) {
    const start = day + 9 * 3_600_000;
    const end = start + minutes * 60_000;
    insert.run(
      randomUUID(),
      start,
      end,
      intention,
      minutes,
      iso(day),
      start,
      end,
      end,
      minutes * 60_000,
      end,
      minutes,
      quality,
      notes,
    );
  }
  db.close();
}

/** Distractions at local `hour` on each UTC-midnight `day`. */
export function seedDistractions(dataDir, entries) {
  const db = new DatabaseSync(join(dataDir, "deepwork.db"));
  const insert = db.prepare(`INSERT INTO distractions (id, created_at, updated_at, deleted_at,
    session_id, occurred_at, local_date, note) VALUES (?, ?, ?, NULL, NULL, ?, ?, '')`);
  for (const { day, hour } of entries) {
    const d = new Date(day);
    const at = new Date(d.getUTCFullYear(), d.getUTCMonth(), d.getUTCDate(), hour).getTime();
    insert.run(randomUUID(), at, at, at, iso(day));
  }
  db.close();
}

/**
 * A day's plan as revisions: `[{ replanFrom, blocks: [{ key, kind, title, start, end }] }]`,
 * times in minutes after local midnight.
 */
export function seedPlan(dataDir, date, revisions) {
  const db = new DatabaseSync(join(dataDir, "deepwork.db"));
  const rev = db.prepare(`INSERT INTO plan_revisions (id, created_at, updated_at, deleted_at,
    local_date, number, replan_from) VALUES (?, ?, ?, NULL, ?, ?, ?)`);
  const block = db.prepare(`INSERT INTO plan_blocks (id, created_at, updated_at, deleted_at,
    revision_id, key, kind, title, start_min, end_min) VALUES (?, ?, ?, NULL, ?, ?, ?, ?, ?, ?)`);
  const now = Date.now();
  revisions.forEach(({ replanFrom = null, blocks }, i) => {
    const id = randomUUID();
    rev.run(id, now + i, now + i, date, i + 1, replanFrom);
    for (const b of blocks) {
      block.run(
        randomUUID(),
        now + i,
        now + i,
        id,
        b.key ?? randomUUID(),
        b.kind,
        b.title,
        b.start,
        b.end,
      );
    }
  });
  db.close();
}

/** Rows for small tables: `{ table: [{ column: value }] }`; sync columns are filled in. */
export function seedRows(dataDir, tables) {
  const db = new DatabaseSync(join(dataDir, "deepwork.db"));
  const now = Date.now();
  for (const [table, rows] of Object.entries(tables)) {
    for (const row of rows) {
      const full = { id: randomUUID(), created_at: now, updated_at: now, deleted_at: null, ...row };
      const cols = Object.keys(full);
      db.prepare(
        `INSERT INTO ${table} (${cols.join(", ")}) VALUES (${cols.map(() => "?").join(", ")})`,
      ).run(...Object.values(full));
    }
  }
  db.close();
}
