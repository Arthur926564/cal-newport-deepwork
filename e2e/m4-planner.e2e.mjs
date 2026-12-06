import assert from "node:assert/strict";
import { test } from "node:test";
import { freshDataDir, launch, waitFor } from "./harness.mjs";

/** Today at hh:mm local time, as epoch ms. */
function todayAt(h, m = 0) {
  const d = new Date();
  if (d.getHours() < 4) d.setDate(d.getDate() - 1); // The app's day starts at 04:00.
  d.setHours(h, m, 0, 0);
  return d.getTime();
}

const blocks = (app) =>
  app.execute(`return [...document.querySelectorAll('[data-block]')].map(b => ({
    kind: b.dataset.kind, text: b.innerText.replace(/\\n/g, ' '), selected: b.getAttribute('aria-selected') === 'true',
    locked: b.className.includes('opacity-60') }))`);

/** Viewport point at minute `min` on the timeline. */
const pointAt = (app, min) =>
  app.execute(
    `const t = document.querySelector('[data-testid=timeline]').getBoundingClientRect();
     return { x: t.left + 120, y: t.top + (arguments[0] - 240) * 1.2 };`,
    min,
  );

test("plan a day, re-plan from now, start a session from a deep block", async () => {
  const dataDir = freshDataDir();
  let app = await launch({ dataDir, env: { DEEPWORK_FAKE_NOW: String(todayAt(10)) } });
  try {
    await app.goTo("plan");
    await app.waitForText("today", "[data-testid=plan-date]");
    await app.waitForText("No blocks yet");

    // Keyboard: new block at the current time, named straight away.
    await app.press("n");
    await waitFor(
      () => app.execute("return document.activeElement?.name === 'blockTitle'"),
      "title focus",
    );
    await app.type("input[name=blockTitle]", "Write chapter 3");
    await app.press("Enter");
    await app.press("Escape");
    await waitFor(
      async () => (await blocks(app))[0]?.text === "Write chapter 3 10:00–11:00",
      "first block",
    );

    // Mouse: draw a block from 11:30 to 12:30, then make it shallow and move it 15 min later.
    await app.drag(await pointAt(app, 690), await pointAt(app, 750));
    await waitFor(async () => (await blocks(app)).length === 2, "drawn block");
    await app.type("input[name=blockTitle]", "Email and chat");
    await app.press("Enter");
    await app.press("t");
    await app.press("Shift", "ArrowDown");
    await waitFor(async () => {
      const b = (await blocks(app))[1];
      return b?.kind === "shallow" && b.text === "Email and chat 11:45–12:45";
    }, "edited block");

    // Resize it with the mouse by dragging its bottom edge to 13:00.
    const edge = await app.execute(
      `const r = document.querySelectorAll('[data-block]')[1].getBoundingClientRect(); return { x: r.left + 40, y: r.bottom - 2 };`,
    );
    await app.drag(edge, await pointAt(app, 780));
    await waitFor(async () => (await blocks(app))[1]?.text.endsWith("11:45–13:00"), "resized");
    await app.press("Escape");
    await app.waitForText("1 h 15 min", "[data-testid=total-shallow]");
  } finally {
    await app.quit();
  }

  // 10:30: the morning went off plan.
  app = await launch({ dataDir, env: { DEEPWORK_FAKE_NOW: String(todayAt(10, 30)) } });
  try {
    await app.goTo("plan");
    await app.waitForText("Re-plan from now");
    await app.press("r");
    await app.waitForText("Re-planned at 10:30");
    await app.waitForText("1", "[data-testid=replans-day]");
    await app.waitForText("1", "[data-testid=replans-week]");
    const now = await blocks(app);
    assert.deepEqual(
      now.map((b) => [b.text, b.locked]),
      [
        ["Write chapter 3 10:00–10:30", true],
        ["Write chapter 3 10:30–11:00", false],
        ["Email and chat 11:45–13:00", false],
      ],
    );
    await app.screenshot("m4-replanned");

    // The first version is still there, read-only.
    await app.click("[aria-label=Revisions] button:nth-of-type(1)");
    await app.waitForText("Showing an earlier version");
    assert.equal((await blocks(app)).length, 2);
    await app.click("[aria-label=Revisions] button:nth-of-type(2)");
    await waitFor(async () => (await blocks(app)).length === 3, "back to latest");

    // Start a session from the remaining deep block.
    await app.press("j");
    await app.press("j");
    await waitFor(
      async () => (await blocks(app)).find((b) => b.selected)?.text.includes("10:30"),
      "selected remainder",
    );
    await app.press("s");
    await app.waitForText("Write chapter 3", "[data-testid=intention]");
    await waitFor(
      async () => /^(30:00|29:5\d)$/.test(await app.text("[data-testid=remaining]")),
      "30 min planned",
    );

    await app.goTo("plan");
    await app.waitForText("in session", "[data-testid=timeline]");
    await app.screenshot("m4-in-session");
  } finally {
    await app.quit();
  }
});
