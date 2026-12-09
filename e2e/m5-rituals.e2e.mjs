import assert from "node:assert/strict";
import { setTimeout as sleep } from "node:timers/promises";
import { test } from "node:test";
import { freshDataDir, launch, notificationHost, waitFor } from "./harness.mjs";
import { appToday, monday, seedDistractions, seedSessions } from "./seed.mjs";

const DAY = 86_400_000;
/** Local time on the app's day `offset` days from today. */
function at(offset, h, m = 0) {
  const d = new Date(appToday() + offset * DAY);
  return new Date(d.getUTCFullYear(), d.getUTCMonth(), d.getUTCDate(), h, m).getTime();
}
const fake = (ms) => ({ CLOISTER_FAKE_NOW: String(ms) });

test("shutdown ritual: edit, review tomorrow, complete, calm until morning", async (t) => {
  const notes = notificationHost();
  t.after(() => notes.stop());
  await sleep(400);
  const dataDir = freshDataDir();
  let app = await launch({ dataDir, env: fake(at(0, 18)) });
  try {
    // 18:00 is past the default 17:30 reminder.
    await waitFor(
      () => notes.read().some((n) => n.summary === "Time to shut down"),
      "shutdown reminder",
    );

    await app.goTo("shutdown");
    await app.waitForText("Check email and messages one last time");
    await app.clickButton("Edit checklist");
    await app.type("input[name=item-4]", "Close the laptop and say: shutdown complete");
    await app.clickButton("Add step");
    await app.type("input[name=item-5]", "Water the plants");
    await app.clickButton("Save checklist");
    await app.waitForText("Water the plants");
    await app.waitForText("Close the laptop");

    await app.execute("document.querySelectorAll('input[type=checkbox]')[0].click()");
    await app.execute("document.querySelectorAll('input[type=checkbox]')[1].click()");
    await app.waitForText("4 steps unticked");

    // Review tomorrow: nothing yet, so plan its first block from here.
    await app.waitForText("Nothing planned yet");
    await app.clickButton("Open in the planner");
    await waitFor(
      async () => !(await app.text("[data-testid=plan-date]")).includes("today"),
      "tomorrow's plan",
    );
    await app.press("n");
    await app.type("input[name=blockTitle]", "Thesis: results section");
    await app.press("Enter");
    await app.goTo("shutdown");
    await app.waitForText("Thesis: results section", "[data-testid=tomorrow]");
    await app.screenshot("m5-shutdown");

    await app.execute("document.querySelector('input[type=checkbox]').focus()");
    await app.press("Control", "Enter");
    await app.waitForText("Your workday is over.", "[data-testid=calm]");
    await app.waitForText("Tomorrow starts with “Thesis: results section” at 09:00");
    await app.screenshot("m5-calm");
  } finally {
    await app.quit();
  }

  // Later that night: still calm. The reminder is not repeated after the shutdown.
  const before = notes.read().length;
  app = await launch({ dataDir, env: fake(at(0, 23)) });
  try {
    await app.waitForText("Your workday is over.", "[data-testid=calm]");
    await sleep(1500);
    assert.equal(notes.read().length, before, "no reminder after shutdown");
    // The explicit way out.
    await app.clickButton("Reopen the workday");
    await app.clickButton("Reopen workday");
    await app.waitForText("Start a deep session", "h1");
  } finally {
    await app.quit();
  }

  // Next morning the app is back, the checklist fresh.
  app = await launch({ dataDir, env: fake(at(1, 8)) });
  try {
    await app.waitForText("Start a deep session", "h1");
    await app.goTo("shutdown");
    await app.waitForText("6 steps unticked");
  } finally {
    await app.quit();
  }
});

test("weekly review: numbers, best and worst, distractions, target, next week's blocks", async (t) => {
  const notes = notificationHost();
  t.after(() => notes.stop());
  await sleep(400);
  const dataDir = freshDataDir();
  let app = await launch({ dataDir });
  await app.quit();

  // Review on this week's Friday at 16:00 (default review: Friday 15:00).
  const week = monday(appToday());
  const friday = (week + 4 * DAY - appToday()) / DAY;
  seedSessions(dataDir, [
    { day: week, minutes: 120, quality: 5, intention: "Proof of lemma 4" },
    {
      day: week + DAY,
      minutes: 45,
      quality: 2,
      intention: "Literature notes",
      notes: "Kept checking chat",
    },
    { day: week + 2 * DAY, minutes: 90, quality: 4, intention: "Refactor parser" },
  ]);
  seedDistractions(dataDir, [
    { day: week + DAY, hour: 14 },
    { day: week + DAY, hour: 14 },
    { day: week + 2 * DAY, hour: 10 },
  ]);

  app = await launch({ dataDir, env: fake(at(friday, 16)) });
  try {
    await waitFor(() => notes.read().some((n) => n.summary === "Weekly review"), "review reminder");
    await app.goTo("review");
    await app.waitForText("4 h 15 min");
    await app.waitForText("5 h 45 min short of the target");

    await app.clickButton("Next");
    await app.waitForText("Proof of lemma 4", "[data-testid=best-worst]");
    await app.waitForText("Literature notes", "[data-testid=best-worst]");

    await app.clickButton("Next");
    await app.waitForText("3 urges resisted, 0.7 per deep hour.", "[data-testid=urges]");
    await app.waitForText("Most urges came around 14:00 (2) and 10:00 (1).");
    await app.waitForText("Kept checking chat");
    await app.screenshot("m5-review-distractions");

    await app.clickButton("Next");
    await app.type("textarea[name=wentWell]", "Starting at 8 before email");
    await app.type("textarea[name=toChange]", "Chat closed during afternoon blocks");
    await app.clickButton("Next");
    await app.type("input[name=nextTarget]", "12");
    await app.clickButton("Next");

    const nextMonday = new Date(week + 7 * DAY).toISOString().slice(0, 10);
    const form = `form[aria-label^='Add a deep block'][aria-label$='${new Date(week + 7 * DAY).getUTCDate()} ${["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][new Date(week + 7 * DAY).getUTCMonth()]}']`;
    await app.type(`${form} input[aria-label=Focus]`, "Thesis: discussion");
    await app.execute(`document.querySelector("${form.replace(/"/g, '\\"')} button").click()`);
    await app.waitForText("1 h 30 min", "[data-testid=planned-total]");
    await app.waitForText("09:00–10:30 Thesis: discussion");
    await app.screenshot("m5-review-plan");
    await app.clickButton("Complete review");
    await app.waitForText("Reviewed. You can still change it.");
    await app.waitForText("Earlier reviews");

    // The block is in next Monday's plan, and next week's target is 12 h.
    await app.goTo("plan");
    await app.press("]");
    for (
      let i = 0;
      i < 7 &&
      !(await app.text("[data-testid=plan-date]")).includes(
        String(new Date(nextMonday).getUTCDate()),
      );
      i++
    )
      await app.press("]");
    await app.waitForText("Thesis: discussion", "[data-testid=timeline]");
  } finally {
    await app.quit();
  }

  app = await launch({ dataDir, env: fake(at(friday + 3, 10)) });
  try {
    await app.goTo("scoreboard");
    await app.waitForText("of 12 h", "[data-testid=week-total]");
  } finally {
    await app.quit();
  }
});
