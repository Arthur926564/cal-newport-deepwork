import assert from "node:assert/strict";
import { test } from "node:test";
import { freshDataDir, launch, waitFor } from "./harness.mjs";
import { appToday, monday, seedSessions } from "./seed.mjs";

const DAY = 86_400_000;

test("scoreboard: goal, weekly target, streak and heatmap from logged time only", async () => {
  const dataDir = freshDataDir();
  let app = await launch({ dataDir });
  await app.quit();

  const today = appToday();
  const thisWeek = monday(today);
  const days = new Map();
  // Three full weeks above the default 10 h target, then a weak week that breaks the streak.
  for (let w = 1; w <= 3; w++)
    for (let d = 0; d < 5; d++) days.set(thisWeek - w * 7 * DAY + d * DAY, 150);
  days.set(thisWeek - 4 * 7 * DAY, 120);
  for (let w = 5; w <= 11; w++) days.set(thisWeek - w * 7 * DAY + DAY, 30 * w);
  days.set(today, 75);
  seedSessions(dataDir, days);

  app = await launch({ dataDir });
  try {
    await app.press("Escape");
    await app.press("2");
    await app.waitForText("Scoreboard", "h1");

    await app.type("input[name=goal]", "Submit the thesis draft by March");
    await app.clickButton("Save goal");
    await app.waitForText("Submit the thesis draft by March", "[data-testid=goal]");

    await app.waitForText("1 h 15 min", "[data-testid=week-total]");
    await app.waitForText("of 10 h", "[data-testid=week-total]");
    assert.equal(await app.text("[data-testid=streak]"), "3");

    // Raise this week's target; earlier weeks keep theirs.
    await app.clickButton("Set your weekly target");
    await app.type("input[name=targetHours]", "8");
    await app.clickButton("Save");
    await app.waitForText("of 8 h", "[data-testid=week-total]");
    assert.equal(await app.text("[data-testid=streak]"), "3", "past weeks were not re-scored");

    const levels = await app.execute(
      "return [...document.querySelectorAll('[data-testid=heatmap] [data-level]')].map(c => c.dataset.level)",
    );
    assert.equal(levels.length, 84);
    assert.ok(levels.includes("4") && levels.includes("0"));
    const futureDays = Math.round((thisWeek + 6 * DAY - today) / DAY);
    assert.equal(levels.filter((l) => l === "future").length, futureDays);

    const lastMonday = new Date(thisWeek - 7 * DAY).toISOString().slice(0, 10);
    await app.hover(`[data-date='${lastMonday}']`);
    await waitFor(async () => /: 2 h 30 min/.test(await app.text("[role=tooltip]")), "tooltip");
    await app.screenshot("m3-heatmap");
    await app.execute("document.querySelector('main').scrollTo(0, 0)");
    await app.screenshot("m3-scoreboard");
  } finally {
    await app.quit();
  }
});
