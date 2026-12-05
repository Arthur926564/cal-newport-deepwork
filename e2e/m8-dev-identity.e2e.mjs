import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { join, resolve } from "node:path";
import { test } from "node:test";
import { launch, runCli, waitFor } from "./harness.mjs";

const xdgData = join(process.env.E2E_TMP, "data");
const installed = resolve(import.meta.dirname, "../packaging/arch/pkg/deepwork/usr/bin/deepwork");

test("builds from the repo are a separate dev app with their own data folder", async () => {
  const app = await launch({ dataDir: null });
  try {
    await app.waitForText("dev build", "[data-testid=dev-badge]");
    await app.goTo("settings");
    await app.waitForText(join(xdgData, "local.deepwork.app.dev"));
    assert.ok(existsSync(join(xdgData, "local.deepwork.app.dev", "deepwork.db")));
    assert.ok(
      !existsSync(join(xdgData, "local.deepwork.app")),
      "the real data folder is untouched",
    );
  } finally {
    await app.quit();
  }
});

test(
  "a dev build runs next to the installed app without touching it",
  { skip: !existsSync(installed) && "no packaged binary (run `make package`)" },
  async () => {
    const real = await launch({ dataDir: null, binary: installed });
    try {
      await real.waitForText("Start a deep session", "h1");
      assert.equal(
        await real.execute("return Boolean(document.querySelector('[data-testid=dev-badge]'))"),
        false,
      );
      // The dev build starts as its own instance instead of handing over to the real one.
      const dev = await launch({ dataDir: null });
      try {
        await dev.waitForText("dev build", "[data-testid=dev-badge]");
        await dev.type("textarea[name=intention]", "Hack on the app");
        await dev.press("Control", "Enter");
        await dev.waitForText("Hack on the app", "[data-testid=intention]");
        // A CLI action from the repo binary goes to the dev app only.
        runCli(undefined, "--distraction");
        await waitFor(
          async () => (await dev.text("[data-testid=distraction-count]")) === "1",
          "dev tally",
        );
        await real.goTo("settings");
        await real.waitForText(join(xdgData, "local.deepwork.app"));
        await real.goTo("focus");
        await real.waitForText("Start a deep session", "h1");
      } finally {
        await dev.quit();
      }
    } finally {
      await real.quit();
    }
  },
);
