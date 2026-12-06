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
    kind: b.dataset.kind, recurring: b.hasAttribute('data-recurring'),
    text: b.innerText.replace(/\\n/g, ' ') }))`);

/** Move `days` days forward in the plan (backward when negative). */
async function shift(app, days) {
  // One day at a time: a key pressed before the next day has loaded would move from the
  // old one again.
  for (let i = 0; i < Math.abs(days); i++) {
    const before = await app.text("[data-testid=plan-date]");
    await app.press(days > 0 ? "]" : "[");
    await waitFor(async () => (await app.text("[data-testid=plan-date]")) !== before, "moved");
  }
}

/**
 * Replace a filled text field's value and press Enter. WebDriver's clear doesn't empty a
 * React-controlled input that already has text, so set it the way the harness sets selects.
 */
async function fill(app, css, value) {
  await app.execute(
    `const el = document.querySelector(arguments[0]);
     el.focus();
     Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(el, arguments[1]);
     el.dispatchEvent(new Event("input", { bubbles: true }));`,
    css,
    value,
  );
  await app.press("Enter");
}

const only = async (app, title) => {
  const [b, ...rest] = await blocks(app);
  return rest.length === 0 && b?.kind === "commitment" && b.recurring && b.text.includes(title);
};

test("a weekly commitment repeats, follows edits, and stops", async () => {
  const dataDir = freshDataDir();
  const app = await launch({ dataDir, env: { DEEPWORK_FAKE_NOW: String(todayAt(10)) } });
  try {
    await app.goTo("plan");
    await app.waitForText("No blocks yet");

    // TA this afternoon, as a commitment.
    await app.press("n");
    await waitFor(
      () => app.execute("return document.activeElement?.name === 'blockTitle'"),
      "title focus",
    );
    await app.type("input[name=blockTitle]", "TA CS-200");
    await app.press("Enter");
    await app.clickButton("Commitment");
    await fill(app, "input[name=blockEnd]", "16:00");
    await fill(app, "input[name=blockStart]", "14:15");
    await waitFor(async () => {
      const [b] = await blocks(app);
      return b?.kind === "commitment" && b.text.endsWith("TA CS-200 14:15–16:00");
    }, "commitment block");

    // Repeat it on this weekday for 14 weeks.
    await app.clickButton("Repeat weekly");
    await app.clickButton("Repeat");
    await waitFor(async () => (await blocks(app))[0]?.recurring, "linked to its rule");
    await app.waitForText("Every", "[data-testid=repeat]");
    await app.screenshot("m10-repeat");

    // Tomorrow is free; next week has it.
    await app.press("Escape");
    await shift(app, 1);
    await app.waitForText("No blocks yet");
    await shift(app, 6);
    await waitFor(() => only(app, "TA CS-200 14:15–16:00"), "next week");

    // Rename next week's copy, then apply that to it and the following ones.
    await app.press("j");
    await fill(app, "input[name=blockTitle]", "TA CS-200 lab");
    await app.waitForText("Changed on this day only");
    await app.clickButton("Apply to following");
    await app.clickButton("Apply to this and following");
    await app.waitForText("Change repeat", "[data-testid=repeat]");

    await app.press("Escape");
    await shift(app, 7);
    await waitFor(() => only(app, "TA CS-200 lab"), "the week after follows");

    // Today keeps its name: edits apply from the day you make them. The rule split in two.
    await app.press(".");
    await waitFor(() => only(app, "TA CS-200 14:15"), "today unchanged");
    await app.press("Escape");
    await waitFor(
      async () =>
        (await app.execute("return document.querySelectorAll('[data-testid=rule]').length")) === 2,
      "two rules listed",
    );
    await app.waitForText("TA CS-200 lab", "aside");
    await app.screenshot("m10-summary");

    // Two weeks from now: delete this and later.
    await shift(app, 14);
    await waitFor(() => only(app, "TA CS-200 lab"), "two weeks out");
    await app.press("j");
    await app.clickButton("Delete this and later");
    await app.waitForText("No blocks yet");
    await shift(app, 7);
    await app.waitForText("No blocks yet");
    await shift(app, -14);
    await waitFor(() => only(app, "TA CS-200 lab"), "next week kept");
  } finally {
    await app.quit();
  }
});
