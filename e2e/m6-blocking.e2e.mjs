import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdirSync, readFileSync, symlinkSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { test } from "node:test";
import { appPid, freshDataDir, launch, waitFor } from "./harness.mjs";

const tmp = process.env.E2E_TMP;
const readLog = (path) => {
  try {
    return readFileSync(path, "utf8")
      .trim()
      .split("\n")
      .filter(Boolean)
      .map((l) => JSON.parse(l));
  } catch {
    return [];
  }
};
const alive = (pid) => {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
};

async function startSession(app, intention) {
  await app.goTo("focus");
  await app.type("textarea[name=intention]", intention);
  await app.press("Control", "Enter");
  await app.waitForText(intention, "[data-testid=intention]");
}

test("blocklist follows the session and the schedule (dry run)", async (t) => {
  // A harmless stand-in for a distracting app, with a name nothing else has.
  const name = `dwfake${process.pid % 10000}`;
  const link = join(tmp, name);
  symlinkSync("/usr/bin/sleep", link);
  const fake = spawn(link, ["120"], { stdio: "ignore" });
  t.after(() => fake.kill());

  const log = join(tmp, `blocker-${Date.now()}.jsonl`);
  // A Monday at 10:00 local time, inside the default schedule and outside its windows.
  const monday = new Date(2026, 10, 30, 10, 0).getTime();
  const app = await launch({
    env: { CLOISTER_BLOCKER: `dry-run:${log}`, CLOISTER_FAKE_NOW: String(monday) },
  });
  try {
    await waitFor(() => readLog(log).some((l) => l.op === "clear"), "startup clean-up");
    await app.goTo("blocking");
    await app.waitForText("Nothing is blocked. Blocking starts with your next deep session.");
    await app.waitForText("Dry run", "[data-testid=helper]");

    await app.type("input[name=add-site]", "youtube.com");
    await app.press("Enter");
    await app.type("input[name=add-site]", "https://www.reddit.com/r/rust");
    await app.press("Enter");
    await app.type("input[name=add-site]", "not a site");
    await app.press("Enter");
    await app.waitForText("is not a site name");
    await app.type("input[name=add-app]", name);
    await app.press("Enter");
    await app.waitForText("www.reddit.com", "[data-testid=list-site]");
    await app.waitForText(name, "[data-testid=list-app]");

    await startSession(app, "Write the blocking chapter");
    const apply = await waitFor(() => readLog(log).find((l) => l.op === "apply"), "apply");
    assert.deepEqual(apply.domains, [
      "m.reddit.com",
      "m.youtube.com",
      "reddit.com",
      "www.reddit.com",
      "www.youtube.com",
      "youtube.com",
    ]);
    const stop = await waitFor(() => readLog(log).find((l) => l.op === "stop"), "stop");
    assert.deepEqual(stop, { op: "stop", pid: fake.pid, app: name });
    assert.ok(alive(fake.pid), "a dry run never signals anything");

    await app.goTo("blocking");
    await app.waitForText("Blocking 2 sites and 1 app during your deep session.");
    await app.waitForText(`Would have closed: ${name}`);
    await app.screenshot("m6-blocking-session");

    await app.goTo("focus");
    await app.press("e");
    await app.press("Enter");
    await app.waitForText("Log your session", "h1");
    await waitFor(() => readLog(log).at(-1)?.op === "clear", "clear after the session");

    // Scheduled internet blocks: 10:00 on a Monday is outside the default windows.
    await app.goTo("blocking");
    await app.click("input[name=scheduleEnabled]");
    await app.clickButton("Save schedule");
    await app.waitForText("Blocking 2 sites and 1 app until 12:30, your next internet window.");
    await waitFor(() => readLog(log).at(-1)?.op !== "clear", "scheduled block applied");
    await app.screenshot("m6-blocking-schedule");
  } finally {
    await app.quit();
  }
});

test("with a test socket, the system's own helper unit is never looked at", async () => {
  // A test socket nobody listens on: the helper looks off, but only the installed app,
  // talking to the system's helper, may offer the button (and run systemctl).
  const env = { CLOISTER_BLOCKD_SOCKET: join(tmp, "nobody.sock") };
  const app = await launch({ env });
  try {
    await app.goTo("blocking");
    await app.waitForText("until the helper is installed", "[data-testid=helper]");
    const button = await app.execute(
      "return document.querySelector('[data-testid=turn-on-helper]') !== null",
    );
    assert.equal(button, false, "no Turn on button in tests");
  } finally {
    await app.quit();
  }
});

test("installed but off: the button is offered, and a test build is refused", async () => {
  const units = join(tmp, "units");
  mkdirSync(units, { recursive: true });
  writeFileSync(join(units, "cloister-blockd@.service"), "[Unit]\n");
  const env = {
    CLOISTER_BLOCKD_SOCKET: join(tmp, "nobody.sock"),
    CLOISTER_BLOCKD_UNIT_DIR: units,
  };
  const app = await launch({ env });
  try {
    await app.goTo("blocking");
    await app.waitForText("installed but off", "[data-testid=helper]");
    await app.clickButton("Turn on site blocking");
    // Never runs systemctl here: only the installed app talking to the real helper may. A
    // refusal suggests no command: running it would do what the app just refused.
    await app.waitForText("Only the installed app", "[data-testid=turn-on-helper]");
    const command = await app.execute(
      "return document.querySelector('[data-testid=turn-on-helper] pre') !== null",
    );
    assert.equal(command, false, "no command after a refusal");
    await app.screenshot("m6-turn-on-refused");
  } finally {
    await app.quit();
  }
});

test("a crashed app never leaves sites blocked: the real helper drops the lease", async (t) => {
  const hosts = join(tmp, "hosts");
  const original = "127.0.0.1 localhost\n::1 localhost\n";
  writeFileSync(hosts, original);
  const socket = join(tmp, "blockd.sock");
  const daemon = spawn(
    resolve(import.meta.dirname, "../target/release/cloister-blockd"),
    ["--hosts", hosts, "--socket", socket],
    { stdio: "inherit" },
  );
  t.after(() => daemon.kill());
  await waitFor(() => readFileSync(hosts, "utf8") === original, "daemon up");

  const dataDir = freshDataDir();
  const env = { CLOISTER_BLOCKD_SOCKET: socket, CLOISTER_BLOCK_LEASE_SECS: "3" };
  let app = await launch({ dataDir, env });
  try {
    await app.goTo("blocking");
    await app.waitForText("Site blocking helper connected.");
    await app.type("input[name=add-site]", "news.ycombinator.com");
    await app.press("Enter");
    await startSession(app, "No HN today");
    await waitFor(
      () => readFileSync(hosts, "utf8").includes("0.0.0.0 news.ycombinator.com"),
      "blocked",
    );
    assert.ok(
      readFileSync(hosts, "utf8").startsWith(original),
      "the rest of the file is untouched",
    );

    // Renewals keep it alive well past one lease.
    await sleep(5000);
    assert.ok(readFileSync(hosts, "utf8").includes("news.ycombinator.com"), "renewed");

    // Crash: SIGKILL, so the app gets no chance to clean up.
    const pid = appPid(dataDir);
    assert.ok(pid, "found the app process");
    process.kill(pid, "SIGKILL");
  } finally {
    await app.quit();
  }
  await waitFor(
    () => readFileSync(hosts, "utf8") === original,
    "lease expiry restores hosts",
    8000,
  );

  // Restarting with the session still open re-applies the block, and ending it lifts it.
  app = await launch({ dataDir, env });
  try {
    await waitFor(() => readFileSync(hosts, "utf8").includes("news.ycombinator.com"), "re-applied");
    await app.goTo("focus");
    await app.press("e");
    await app.press("a");
    await waitFor(() => readFileSync(hosts, "utf8") === original, "lifted when the session ends");
  } finally {
    await app.quit();
  }
});
