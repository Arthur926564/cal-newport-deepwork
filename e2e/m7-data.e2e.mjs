import assert from "node:assert/strict";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { freshDataDir, launch, waitFor } from "./harness.mjs";

const exports = process.env.DEEPWORK_EXPORT_DIR;
const statusPath = async (app) => {
  await app.waitForText("Exported to", "[data-testid=data-status]");
  return (await app.text("[data-testid=data-status]")).replace("Exported to ", "").trim();
};
const withoutStamp = (doc) => ({ ...doc, exportedAt: 0 });

test("export JSON and CSV, change things, import restores them exactly", async () => {
  const dataDir = freshDataDir();
  const app = await launch({ dataDir });
  try {
    // Some data worth keeping.
    await app.goTo("scoreboard");
    await app.type("input[name=goal]", "Finish the compiler");
    await app.clickButton("Save goal");
    await app.waitForText("Finish the compiler", "[data-testid=goal]");
    await app.goTo("focus");
    await app.type("textarea[name=intention]", "Type checker, part 2");
    await app.press("Control", "Enter");
    await app.waitForText("Type checker, part 2", "[data-testid=intention]");
    await app.press("e");
    await app.press("Enter");
    await app.clickButton("Save log");
    await app.waitForText("Start a deep session", "h1");

    await app.goTo("settings");
    await app.clickButton("Export JSON");
    const jsonPath = await statusPath(app);
    assert.ok(jsonPath.startsWith(exports) && existsSync(jsonPath), jsonPath);
    const first = JSON.parse(readFileSync(jsonPath, "utf8"));
    assert.equal(first.format, "deepwork-export");
    assert.equal(first.tables.goals[0].statement, "Finish the compiler");
    assert.equal(first.tables.sessions[0].intention, "Type checker, part 2");

    await app.clickButton("Export CSV");
    await waitFor(
      async () => (await app.text("[data-testid=data-status]")).includes("deepwork-csv-"),
      "csv",
    );
    const csvDir = await statusPath(app);
    assert.ok(readdirSync(csvDir).includes("sessions.csv"));
    assert.match(readFileSync(join(csvDir, "sessions.csv"), "utf8"), /Type checker, part 2/);

    // Change things after the export.
    await app.goTo("scoreboard");
    await app.clickButton("Change goal");
    await app.type("input[name=goal]", "Something else entirely");
    await app.clickButton("Save goal");
    await app.waitForText("Something else entirely", "[data-testid=goal]");

    // Import the export: confirm, then everything is as it was.
    await app.goTo("settings");
    await app.upload("input[name=importFile]", jsonPath);
    await app.waitForText("Replace all your data with");
    await app.screenshot("m7-import-confirm");
    await app.clickButton("Replace my data");
    await app.waitForText("Imported", "[data-testid=data-status]");
    const backup = (await app.text("[data-testid=data-status]")).split("Backup: ")[1].trim();
    assert.ok(existsSync(backup), "backup written before import");

    await app.goTo("scoreboard");
    await app.waitForText("Finish the compiler", "[data-testid=goal]");

    await app.goTo("settings");
    await app.clickButton("Export JSON");
    await waitFor(async () => (await statusPath(app)) !== jsonPath, "second export");
    const second = JSON.parse(readFileSync(await statusPath(app), "utf8"));
    assert.deepEqual(
      withoutStamp(second),
      withoutStamp(first),
      "export → import → export is lossless",
    );

    // A file that isn't an export is refused, and nothing changes.
    await app.upload("input[name=importFile]", join(csvDir, "sessions.csv"));
    await app.clickButton("Replace my data");
    await app.waitForText("not valid JSON", "[data-testid=data-status]");
  } finally {
    await app.quit();
  }
});

test("keyboard help opens with ? and closes with Escape", async () => {
  const app = await launch();
  try {
    await app.press("Escape");
    await app.press("?");
    await app.waitForText("Keyboard shortcuts", "[role=dialog]");
    await app.screenshot("m7-keyboard-help");
    await app.press("Escape");
    await waitFor(
      async () => !(await app.execute("return Boolean(document.querySelector('[role=dialog]'))")),
      "closed",
    );
  } finally {
    await app.quit();
  }
});
