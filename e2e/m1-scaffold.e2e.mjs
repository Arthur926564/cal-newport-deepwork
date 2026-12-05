import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { launch, freshDataDir } from "./harness.mjs";

test("shell renders, keyboard navigates, settings survive a restart", async () => {
  const dataDir = freshDataDir();
  let app = await launch({ dataDir });
  try {
    assert.ok(existsSync(join(dataDir, "deepwork.db")), "database created");
    await app.waitForText("Start a deep session", "h1");
    await app.screenshot("m1-focus");

    // Focus starts in the intention field: Escape leaves it, then a bare digit navigates.
    await app.press("2");
    assert.equal(await app.value("textarea[name=intention]"), "2");
    await app.press("Escape");
    await app.press("2");
    await app.waitForText("Settings", "h1");
    await app.select("select[name=dayStartHour]", "6");
    await app.select("select[name=weekStartsOn]", "7");
    await app.clickButton("Save settings");
    await app.waitForText("Settings saved");
    await app.screenshot("m1-settings");
  } finally {
    await app.quit();
  }

  app = await launch({ dataDir });
  try {
    await app.press("Alt", "2");
    assert.equal(await app.value("select[name=dayStartHour]"), "6");
    assert.equal(await app.value("select[name=weekStartsOn]"), "7");
    await app.waitForText(dataDir);
  } finally {
    await app.quit();
  }
});
