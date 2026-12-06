import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { launch, freshDataDir, waitFor } from "./harness.mjs";

test("shell renders, keyboard navigates, settings survive a restart", async () => {
  const dataDir = freshDataDir();
  let app = await launch({ dataDir });
  try {
    assert.ok(existsSync(join(dataDir, "deepwork.db")), "database created");
    await app.waitForText("Start a deep session", "h1");
    await app.screenshot("m1-focus");

    // Focus starts in the intention field: Escape leaves it, then a bare digit navigates.
    const settingsKey = await app.execute(
      "return document.querySelector('[data-view=settings] kbd').textContent",
    );
    await app.press(settingsKey);
    assert.equal(await app.value("textarea[name=intention]"), settingsKey);
    await app.press("Escape");
    await app.press(settingsKey);
    await app.waitForText("Settings", "h1");
    // On screen, not just in the DOM: the page once rendered below a full-height empty view.
    const top = await app.execute(
      "return document.querySelector('h1').getBoundingClientRect().top",
    );
    assert.ok(top >= 0 && top < 200, `settings heading at the top of the page (top: ${top})`);
    await app.select("select[name=dayStartHour]", "6");
    await app.select("select[name=weekStartsOn]", "7");
    await app.clickButton("Save settings");
    await app.waitForText("Settings saved");
    await app.screenshot("m1-settings");

    // The theme applies and saves as soon as it is picked; the form's save keeps it.
    const background = () => app.execute("return getComputedStyle(document.body).backgroundColor");
    const light = await background();
    await app.click("label:has(input[name=theme][value=dark])");
    await waitFor(async () => (await background()) !== light, "dark background");
    assert.equal(await app.execute("return document.documentElement.dataset.theme"), "dark");
    await app.screenshot("m1-settings-dark");
    await app.clickButton("Save settings");
    await app.waitForText("Settings saved");
  } finally {
    await app.quit();
  }

  app = await launch({ dataDir });
  const settingsKey = await app.execute(
    "return document.querySelector('[data-view=settings] kbd').textContent",
  );
  try {
    await app.press("Alt", settingsKey);
    assert.equal(await app.value("select[name=dayStartHour]"), "6");
    assert.equal(await app.value("select[name=weekStartsOn]"), "7");
    assert.equal(await app.execute("return document.documentElement.dataset.theme"), "dark");
    assert.equal(await app.value("input[name=theme]:checked"), "dark");
    await app.waitForText(dataDir);
  } finally {
    await app.quit();
  }
});
