// Demo data and README screenshots: `make screenshots` (writes docs/screenshots/).
import { spawn } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { test } from "node:test";
import { freshDataDir, launch, waitFor } from "./harness.mjs";
import { seedDistractions, seedPlan, seedRows, seedSessions } from "./seed.mjs";

const DAY = 86_400_000;
// Thursday 3 December 2026, 10:20 local time: the plan and the review.
const NOW = new Date(2026, 11, 3, 10, 20).getTime();
// 11:02 the same day: a deep session started at 10:20 is 42 minutes in.
const SESSION_START = NOW;
const LATER = new Date(2026, 11, 3, 11, 2).getTime();
const TODAY = Date.UTC(2026, 11, 3);
const MONDAY = TODAY - 3 * DAY;
const iso = (ms) => new Date(ms).toISOString().slice(0, 10);

const INTENTIONS = [
  "Thesis: related work, section 2.3",
  "Prove the soundness lemma",
  "Type checker: let-polymorphism",
  "Draft the methods chapter",
  "Benchmark harness for the parser",
  "Read and annotate the Hindley–Milner paper",
];

function history() {
  const rows = [];
  // A deterministic, believable rhythm: weekdays mostly, a few gaps, improving over time.
  for (let w = 11; w >= 0; w--) {
    for (let d = 0; d < 7; d++) {
      const day = MONDAY - w * 7 * DAY + d * DAY;
      if (day >= TODAY) continue;
      const seed = ((w * 7 + d) * 2654435761) % 97;
      const weekend = d >= 5;
      if (weekend && seed % 3 !== 0) continue;
      if (!weekend && seed % 11 === 0) continue;
      const base = weekend ? 60 : 90 + (11 - w) * 6;
      const minutes = Math.round((base + (seed % 5) * 20) / 5) * 5;
      rows.push({
        day,
        minutes,
        quality: 2 + (seed % 4),
        intention: INTENTIONS[seed % INTENTIONS.length],
        notes: seed % 7 === 0 ? "Phone buzzed, checked it" : "",
      });
    }
  }
  return rows;
}

test("README screenshots", async () => {
  const dataDir = freshDataDir();
  let app = await launch({ dataDir });
  await app.quit();

  seedSessions(dataDir, history());
  seedDistractions(dataDir, [
    { day: MONDAY - 7 * DAY + DAY, hour: 14 },
    { day: MONDAY - 7 * DAY + DAY, hour: 15 },
    { day: MONDAY - 7 * DAY + 2 * DAY, hour: 11 },
    { day: MONDAY - 7 * DAY + 3 * DAY, hour: 14 },
  ]);
  const keyThesis = "k-thesis";
  const day = [
    { kind: "admin", title: "Plan the day, inbox once", start: 480, end: 510 },
    { key: keyThesis, kind: "deep", title: "Thesis: results chapter", start: 510, end: 660 },
    { kind: "break", title: "Walk", start: 660, end: 690 },
    { kind: "shallow", title: "Email and reviews", start: 690, end: 750 },
    { kind: "break", title: "Lunch", start: 750, end: 810 },
    { kind: "deep", title: "Type checker: error messages", start: 810, end: 930 },
    { kind: "admin", title: "Shutdown ritual", start: 1050, end: 1065 },
  ];
  seedPlan(dataDir, iso(TODAY), [
    { blocks: day },
    {
      replanFrom: 600,
      blocks: [
        day[0],
        { ...day[1], key: "k-thesis-morning", end: 600 },
        { ...day[1], start: 620, end: 700, title: "Thesis: results chapter" },
        { kind: "break", title: "Walk", start: 700, end: 720 },
        { kind: "shallow", title: "Email and reviews", start: 720, end: 750 },
        ...day.slice(4),
      ],
    },
  ]);
  seedRows(dataDir, {
    goals: [
      { statement: "Submit the thesis draft by 1 March", started_on: "2026-09-01", ended_on: null },
    ],
    week_targets: [
      { week_start: iso(MONDAY - 11 * 7 * DAY), target_minutes: 600 },
      { week_start: iso(MONDAY), target_minutes: 720 },
    ],
    blocklist: [
      { kind: "site", value: "news.ycombinator.com", enabled: 1 },
      { kind: "site", value: "reddit.com", enabled: 1 },
      { kind: "site", value: "youtube.com", enabled: 1 },
      { kind: "app", value: "discord", enabled: 1 },
      { kind: "app", value: "telegram-desktop", enabled: 0 },
    ],
  });

  app = await launch({ dataDir, env: { CLOISTER_FAKE_NOW: String(NOW) } });
  try {
    await app.goTo("plan");
    await app.waitForText("Re-planned at 10:00");
    await app.screenshot("plan");

    await app.goTo("scoreboard");
    await app.waitForText("Submit the thesis draft");
    await app.screenshot("scoreboard");

    await app.goTo("review");
    await app.click("[aria-label='Review steps'] li:nth-child(3) button");
    await app.waitForText("urges resisted");
    await app.screenshot("weekly-review");

    await app.goTo("shutdown");
    await app.waitForText("Review tomorrow's plan");
    await app.screenshot("shutdown");
  } finally {
    await app.quit();
  }

  // The deep block's session, already 42 minutes in, so the shots show real focus time.
  seedRows(dataDir, {
    sessions: [
      {
        intention: "Thesis: results chapter",
        location: "Library, third floor",
        rules: "No email, phone in the bag",
        planned_minutes: 80,
        local_date: iso(TODAY),
        started_at: SESSION_START,
        status: "running",
        last_seen_at: LATER,
        interrupted: 0,
        accomplished: "",
        distraction_notes: "",
        plan_block_key: keyThesis,
      },
    ],
  });

  // A real site-blocking helper, unprivileged, on a temporary hosts file: the Blocking
  // screen shows it connected. Apps stay dry-run (e2e/run.sh), so nothing is stopped.
  const hosts = join(process.env.E2E_TMP, "hosts");
  writeFileSync(hosts, "127.0.0.1 localhost\n");
  const socket = join(process.env.E2E_TMP, "blockd.sock");
  const daemon = spawn(
    resolve(import.meta.dirname, "../target/release/cloister-blockd"),
    ["--hosts", hosts, "--socket", socket],
    { stdio: "inherit" },
  );
  app = await launch({
    dataDir,
    env: { CLOISTER_FAKE_NOW: String(LATER), CLOISTER_BLOCKD_SOCKET: socket },
  });
  try {
    await app.waitForText("Thesis: results chapter", "[data-testid=intention]");
    await app.press("d");
    await app.press("d");
    await new Promise((r) => setTimeout(r, 2500));
    await app.screenshot("session");
    await app.invoke("mini_toggle");
    await app.switchTo("mini");
    await app.waitForText("Thesis: results chapter", "[data-testid=mini-intention]");
    await app.screenshot("mini");
    await app.switchTo("main");
    await app.goTo("plan");
    await app.waitForText("In session", "[data-testid=session-chip]");
    await app.execute("document.querySelector('nav').dispatchEvent(new MouseEvent('mouseleave'))");
    await app.screenshot("plan-in-session");

    await app.goTo("blocking");
    await app.waitForText("Site blocking helper connected.");
    await app.waitForText("during your deep session");
    await waitFor(() => readFileSync(hosts, "utf8").includes("reddit.com"), "sites blocked");
    await app.screenshot("blocking");
    await app.goTo("focus");

    await app.press("e");
    await app.press("Enter");
    await app.waitForText("Log your session", "h1");
    await app.clickButton("Focused");
    await app.type("textarea[name=accomplished]", "Results tables and the first two figures");
    await app.screenshot("log");
    await app.clickButton("Save log");

    await app.goTo("shutdown");
    await app.waitForText("Review tomorrow's plan");
    await app.execute("document.querySelector('input[type=checkbox]').focus()");
    await app.press("Control", "Enter");
    await app.waitForText("Your workday is over.");
    await app.screenshot("calm");
  } finally {
    await app.quit();
    daemon.kill();
  }
});
