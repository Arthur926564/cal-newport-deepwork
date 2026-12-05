// Minimal W3C WebDriver client driving the real app through tauri-driver.
import { spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { join, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

const root = resolve(import.meta.dirname, "..");
export const BINARY = join(root, "target/release/deepwork");
const DRIVER = join(root, ".devroot/cargo/bin/tauri-driver");
const SHOTS = join(root, "artifacts/screenshots");
const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";

export const freshDataDir = () => mkdtempSync(join(process.env.E2E_TMP, "app-"));

const freePort = () =>
  new Promise((done) => {
    const server = createServer().listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      server.close(() => done(port));
    });
  });

export async function waitFor(probe, what = "condition", timeout = 10_000) {
  const end = Date.now() + timeout;
  let last;
  for (;;) {
    try {
      const value = await probe();
      if (value) return value;
    } catch (error) {
      last = error;
    }
    if (Date.now() > end) throw new Error(`timed out waiting for ${what}`, { cause: last });
    await sleep(100);
  }
}

export async function launch({ dataDir = freshDataDir(), env = {} } = {}) {
  const [port, nativePort] = [await freePort(), await freePort()];
  const driver = spawn(
    DRIVER,
    [
      "--port",
      port,
      "--native-port",
      nativePort,
      "--native-driver",
      "/usr/bin/WebKitWebDriver",
    ].map(String),
    { env: { ...process.env, DEEPWORK_DATA_DIR: dataDir, ...env }, stdio: "ignore" },
  );
  const base = `http://127.0.0.1:${port}`;

  async function call(method, path, body) {
    const response = await fetch(base + path, {
      method,
      headers: { "content-type": "application/json" },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    const { value } = await response.json();
    if (!response.ok) throw new Error(`${value?.error}: ${value?.message}`);
    return value;
  }

  await waitFor(() => call("GET", "/status"), "tauri-driver");
  const { sessionId } = await call("POST", "/session", {
    capabilities: { alwaysMatch: { "tauri:options": { application: BINARY } } },
  });
  const s = `/session/${sessionId}`;
  const execute = (script, ...args) => call("POST", `${s}/execute/sync`, { script, args });

  const find = (css) =>
    waitFor(
      async () =>
        (await call("POST", `${s}/element`, { using: "css selector", value: css }))[ELEMENT],
      css,
    );

  const app = {
    dataDir,
    execute,
    find,
    text: (css = "body") => execute("return document.querySelector(arguments[0])?.innerText", css),
    waitForText: (text, css = "body") =>
      waitFor(async () => (await app.text(css))?.includes(text), `text "${text}" in ${css}`),
    click: async (css) => call("POST", `${s}/element/${await find(css)}/click`, {}),
    /** Click the first button whose visible text contains `label`. */
    clickButton: (label) =>
      waitFor(
        () =>
          execute(
            `const b = [...document.querySelectorAll("button")]
               .find((b) => !b.disabled && b.innerText.includes(arguments[0]));
             b?.click(); return Boolean(b);`,
            label,
          ),
        `button "${label}"`,
      ),
    type: async (css, value) => {
      const id = await find(css);
      await call("POST", `${s}/element/${id}/clear`, {});
      await call("POST", `${s}/element/${id}/value`, { text: value });
    },
    value: async (css) => {
      await find(css);
      return execute("return document.querySelector(arguments[0]).value", css);
    },
    select: async (css, value) => {
      await find(css);
      await execute(
        `const el = document.querySelector(arguments[0]);
         Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(el, arguments[1]);
         el.dispatchEvent(new Event("change", { bubbles: true }));`,
        css,
        value,
      );
    },
    press: async (...keys) => {
      const actions = [
        ...keys.map((value) => ({ type: "keyDown", value })),
        ...keys.toReversed().map((value) => ({ type: "keyUp", value })),
      ];
      await call("POST", `${s}/actions`, { actions: [{ type: "key", id: "kb", actions }] });
    },
    screenshot: async (name) => {
      mkdirSync(SHOTS, { recursive: true });
      await sleep(250);
      const png = await call("GET", `${s}/screenshot`);
      writeFileSync(join(SHOTS, `${name}.png`), Buffer.from(png, "base64"));
    },
    quit: async () => {
      await call("DELETE", s).catch(() => {});
      driver.kill();
      await sleep(500);
    },
  };

  await waitFor(() => execute("return document.querySelector('nav') !== null"), "app shell");
  return app;
}
