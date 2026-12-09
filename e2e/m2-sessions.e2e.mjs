import assert from "node:assert/strict";
import { setTimeout as sleep } from "node:timers/promises";
import { test } from "node:test";
import { freshDataDir, launch, runCli, trayHost, waitFor, xkey } from "./harness.mjs";

const count = (app) => app.text("[data-testid=distraction-count]").then(Number);

test("a full session: start, distractions, pause, end, log", async (t) => {
  const tray = trayHost();
  t.after(() => tray.stop());
  await sleep(500);
  const dataDir = freshDataDir();
  const app = await launch({ dataDir });
  try {
    await app.type("textarea[name=intention]", "Draft the methods section");
    await app.type("input[name=rules]", "No email");
    await app.clickButton("25 min");
    await app.screenshot("m2-start");
    await app.clickButton("Start session");

    await app.waitForText("Draft the methods section", "[data-testid=intention]");
    const background = () =>
      app.execute(
        "return getComputedStyle(document.querySelector('[data-depth]')).backgroundColor",
      );
    await waitFor(async () => (await background()) === "rgb(11, 36, 51)", "deep background");
    await waitFor(
      async () => /^24:5\d$/.test(await app.text("[data-testid=remaining]")),
      "countdown",
    );

    // Tray shows the remaining time, like a status bar would.
    const item = await waitFor(
      () => tray.read().find((i) => /^2[45]:\d\d$/.test(i.label)),
      "tray label",
    );
    assert.ok(item.menu.includes("Pause"), JSON.stringify(item));
    assert.ok(item.menu.includes("End session"));

    // Distractions: in-app key, the CLI (compositor binding), the X11 global shortcut.
    await app.press("d");
    await waitFor(async () => (await count(app)) === 1, "in-app tally");
    runCli(dataDir, "--distraction");
    await waitFor(async () => (await count(app)) === 2, "CLI tally");
    xkey("Control_L", "Alt_L", "d");
    await waitFor(async () => (await count(app)) === 3, "global shortcut tally");
    await waitFor(
      () => tray.read().some((i) => i.menu.includes("Log distraction (3)")),
      "tray tally",
    );

    // Pause from the keyboard; the timer stops and the tray says so.
    await app.press(" ");
    await app.waitForText("Paused");
    await waitFor(() => tray.read().some((i) => i.label.startsWith("Paused")), "tray paused");
    const frozen = await app.text("[data-testid=remaining]");
    await sleep(1500);
    assert.equal(await app.text("[data-testid=remaining]"), frozen, "paused timer is frozen");
    await app.screenshot("m2-paused");

    // Resume through the global shortcut, then end and log.
    xkey("Control_L", "Alt_L", "s");
    await app.waitForText("Working on");
    await app.screenshot("m2-running");
    await app.press("e");
    await app.waitForText("End and log");
    await app.press("Enter");

    await app.waitForText("Log your session", "h1");
    await app.waitForText("3 urges resisted");
    await waitFor(async () => (await background()) !== "rgb(11, 36, 51)", "surface background");
    await app.clickButton("Absorbed");
    await app.type("textarea[name=accomplished]", "Outline and first two paragraphs");
    await app.screenshot("m2-log");
    await app.clickButton("Save log");

    await app.waitForText("Start a deep session", "h1");
    await app.waitForText("Draft the methods section", "[aria-label='Recent sessions']");
    await app.waitForText("quality 5", "[aria-label='Recent sessions']");
    await waitFor(() => tray.read().some((i) => i.menu.includes("Start session…")), "tray idle");
  } finally {
    await app.quit();
  }
});

test("a session interrupted by a crash comes back paused, without the lost time", async () => {
  const dataDir = freshDataDir();
  let app = await launch({ dataDir });
  try {
    await app.type("textarea[name=intention]", "Prove lemma 3");
    await app.press("Control", "Enter");
    await app.waitForText("Prove lemma 3", "[data-testid=intention]");
  } finally {
    await app.quit(); // The process is killed; no clean shutdown happens.
  }

  // Three hours later.
  app = await launch({ dataDir, env: { CLOISTER_FAKE_NOW: String(Date.now() + 3 * 3600_000) } });
  try {
    await app.waitForText("Paused");
    await app.waitForText("the computer slept");
    await app.waitForText("0 min focused");
    await app.screenshot("m2-interrupted");
    await app.press("e");
    await app.press("a");
    await app.waitForText("Abandoned session");
    await app.waitForText("Log your session", "h1");
  } finally {
    await app.quit();
  }
});

test("abandoned and unlogged sessions never count as logged time", async () => {
  const dataDir = freshDataDir();
  const app = await launch({ dataDir });
  try {
    await app.type("textarea[name=intention]", "Something I'll give up on");
    await app.clickButton("Start session");
    await app.waitForText("Working on");
    await app.clickButton("End");
    await app.clickButton("Abandon");
    await app.waitForText("Abandoned session");
    await app.clickButton("Save log");
    await app.waitForText("(abandoned)", "[aria-label='Recent sessions']");
    await app.waitForText("0 min", "[aria-label='Recent sessions']");
  } finally {
    await app.quit();
  }
});
