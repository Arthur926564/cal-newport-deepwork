import assert from "node:assert/strict";
import { test } from "node:test";
import { freshDataDir, launch, runCli, waitFor } from "./harness.mjs";

test("mini window: minutes only, controls the session, follows it", async () => {
  const dataDir = freshDataDir();
  const app = await launch({ dataDir });
  const visible = () => app.invoke("mini_visible");
  try {
    await app.switchTo("main");
    assert.equal(await visible(), false, "no mini window without a session");

    await app.type("textarea[name=intention]", "Write the parser tests");
    await app.clickButton("25 min");
    await app.press("Control", "Enter");
    await app.waitForText("Write the parser tests", "[data-testid=intention]");

    // M toggles it by hand, whatever the focus is doing.
    const before = await visible();
    await app.press("m");
    await waitFor(async () => (await visible()) === !before, "toggled with M");
    if (before) await app.press("m");
    await waitFor(visible, "shown");

    await app.switchTo("mini");
    await app.waitForText("Write the parser tests", "[data-testid=mini-intention]");
    const time = await app.text("[data-testid=mini-time]");
    assert.match(time, /^2[45]$/, "minutes only, no seconds");
    assert.ok((await app.text("body")).includes("min"));
    // One line, half the old height.
    assert.equal(await app.execute("return window.innerHeight"), 48);
    await app.screenshot("m9-mini");

    await app.clickButton("Urge");
    await app.waitForText("1", "[data-testid=mini-urges]");
    await app.clickButton("Pause");
    await app.waitForText("Paused");
    await app.screenshot("m9-mini-paused");
    // Reaching for it brings the controls; the intention makes room.
    await app.hover("[data-testid=mini-intention]");
    await app.screenshot("m9-mini-hover");

    // The main window saw both.
    await app.switchTo("main");
    await app.waitForText("1", "[data-testid=distraction-count]");
    await app.waitForText("Paused");

    // The command line toggles it too.
    runCli(dataDir, "--mini");
    await waitFor(async () => (await visible()) === false, "hidden with --mini");
    runCli(dataDir, "--mini");
    await waitFor(visible, "shown with --mini");

    // Ending the session puts it away.
    await app.press("e");
    await app.press("Enter");
    await app.waitForText("Log your session", "h1");
    await waitFor(async () => (await visible()) === false, "hidden after the session");
  } finally {
    await app.quit();
  }
});
