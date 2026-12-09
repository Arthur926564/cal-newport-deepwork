// Minimal W3C WebDriver client driving the real app through tauri-driver.
import { execFileSync, spawn } from "node:child_process";
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  readlinkSync,
  writeFileSync,
} from "node:fs";
import { createServer } from "node:net";
import { join, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

const root = resolve(import.meta.dirname, "..");
/** `CLOISTER_BINARY` tests another build, e.g. the one inside the Arch package. */
export const BINARY = process.env.CLOISTER_BINARY ?? join(root, "target/release/cloister");
const DRIVER = join(root, ".devroot/cargo/bin/tauri-driver");
const SHOTS = process.env.SHOTS_DIR ?? join(root, "artifacts/screenshots");
const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";
// WebDriver encodes named keys as private-use codepoints.
const KEYS = {
  Enter: "\uE007",
  Escape: "\uE00C",
  Control: "\uE009",
  Alt: "\uE00A",
  Shift: "\uE008",
  Backspace: "\uE003",
  Delete: "\uE017",
  ArrowUp: "\uE013",
  ArrowDown: "\uE015",
};

export const freshDataDir = () => mkdtempSync(join(process.env.E2E_TMP, "app-"));

/** Run the binary as a second instance; it forwards its flags to the running app and exits. */
export const runCli = (dataDir, ...args) =>
  execFileSync(BINARY, args, {
    env: { ...process.env, ...(dataDir ? { CLOISTER_DATA_DIR: dataDir } : {}) },
    timeout: 10_000,
    stdio: "ignore",
  });

/** PID of the app instance using `dataDir` (found through /proc, like `pgrep`). */
export function appPid(dataDir) {
  for (const entry of readdirSync("/proc")) {
    if (!/^\d+$/.test(entry)) continue;
    try {
      const environ = readFileSync(`/proc/${entry}/environ`, "latin1").split("\0");
      const exe = readlinkSync(`/proc/${entry}/exe`);
      if (exe === BINARY && environ.includes(`CLOISTER_DATA_DIR=${dataDir}`)) return Number(entry);
    } catch {
      // Process gone or not ours.
    }
  }
  return undefined;
}

/** Press keys on the X server, outside the webview, as a real keyboard would. */
export const xkey = (...keys) =>
  execFileSync("python3", ["-I", join(root, "e2e/xkey.py"), ...keys], { timeout: 5_000 });

/** Start a notification daemon on the test bus; `read()` returns what was shown. */
export function notificationHost() {
  const out = join(process.env.E2E_TMP, `notify-${Date.now()}.jsonl`);
  const proc = spawn("python3", ["-I", join(root, "e2e/notifications.py"), out], {
    stdio: "inherit",
  });
  return {
    read: () => {
      try {
        return readFileSync(out, "utf8")
          .trim()
          .split("\n")
          .filter(Boolean)
          .map((l) => JSON.parse(l));
      } catch {
        return [];
      }
    },
    stop: () => proc.kill(),
  };
}

/** Start a tray host on the test bus; `read()` returns the registered items. */
export function trayHost() {
  const out = join(process.env.E2E_TMP, `tray-${Date.now()}.json`);
  const proc = spawn("python3", ["-I", join(root, "e2e/tray_watcher.py"), out], {
    stdio: "inherit",
  });
  return {
    read: () => {
      try {
        return JSON.parse(readFileSync(out, "utf8"));
      } catch {
        return [];
      }
    },
    stop: () => proc.kill(),
  };
}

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

/** `dataDir: null` lets the app use its platform data folder (under the test's XDG dirs). */
export async function launch({ dataDir = freshDataDir(), env = {}, binary = BINARY } = {}) {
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
    {
      env: {
        ...process.env,
        ...(dataDir === null ? {} : { CLOISTER_DATA_DIR: dataDir }),
        ...env,
      },
      stdio: "ignore",
    },
  );
  const base = `http://127.0.0.1:${port}`;

  async function call(method, path, body) {
    const response = await fetch(base + path, {
      method,
      headers: { "content-type": "application/json" },
      body: body === undefined ? undefined : JSON.stringify(body),
      signal: AbortSignal.timeout(30_000),
    });
    const { value } = await response.json();
    if (!response.ok) throw new Error(`${value?.error}: ${value?.message}`);
    return value;
  }

  await waitFor(() => call("GET", "/status"), "tauri-driver");
  const { sessionId } = await call("POST", "/session", {
    capabilities: { alwaysMatch: { "tauri:options": { application: binary } } },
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
    /** Call a backend command from the current window. */
    invoke: (command, args = {}) =>
      call("POST", `${s}/execute/async`, {
        script: `const done = arguments[arguments.length - 1];
          window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(done, (e) => done({ error: e }));`,
        args: [command, args],
      }),
    /** Switch WebDriver to the window whose Tauri label is `label`. */
    switchTo: async (label) => {
      const handles = await call("GET", `${s}/window/handles`);
      for (const handle of handles) {
        await call("POST", `${s}/window`, { handle });
        if (
          (await execute("return window.__TAURI_INTERNALS__.metadata.currentWindow.label")) ===
          label
        )
          return;
      }
      throw new Error(`no window labelled ${label} among ${handles.length}`);
    },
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
            `const all = [...document.querySelectorAll("button")].filter((b) => !b.disabled);
             const b = all.find((b) => b.innerText.trim().startsWith(arguments[0]))
               ?? all.find((b) => b.innerText.includes(arguments[0]));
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
    /** Choose a file in an <input type=file> (no clearing, it may be visually hidden). */
    upload: async (css, path) => {
      const id = await find(css);
      await call("POST", `${s}/element/${id}/value`, { text: path });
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
    press: async (...names) => {
      const keys = names.map((k) => KEYS[k] ?? k);
      const actions = [
        ...keys.map((value) => ({ type: "keyDown", value })),
        ...keys.toReversed().map((value) => ({ type: "keyUp", value })),
      ];
      await call("POST", `${s}/actions`, { actions: [{ type: "key", id: "kb", actions }] });
    },
    hover: async (css) => {
      const id = await find(css);
      await execute(
        "document.querySelector(arguments[0]).scrollIntoView({ block: 'center' })",
        css,
      );
      await call("POST", `${s}/actions`, {
        actions: [
          {
            type: "pointer",
            id: "mouse",
            parameters: { pointerType: "mouse" },
            actions: [{ type: "pointerMove", duration: 0, origin: { [ELEMENT]: id }, x: 0, y: 0 }],
          },
        ],
      });
    },
    /** Mouse drag between two viewport points. */
    drag: async (from, to) => {
      const move = (p) => ({
        type: "pointerMove",
        duration: 0,
        origin: "viewport",
        x: Math.round(p.x),
        y: Math.round(p.y),
      });
      await call("POST", `${s}/actions`, {
        actions: [
          {
            type: "pointer",
            id: "mouse",
            parameters: { pointerType: "mouse" },
            actions: [
              move(from),
              { type: "pointerDown", button: 0 },
              { ...move({ x: (from.x + to.x) / 2, y: (from.y + to.y) / 2 }), duration: 100 },
              { ...move(to), duration: 100 },
              { type: "pointerUp", button: 0 },
            ],
          },
        ],
      });
    },
    /** Press Alt + the digit shown next to a view (works even while a field has focus). */
    goTo: async (view) => {
      const key = await execute(
        `return document.querySelector("[data-view='${view}'] kbd").textContent`,
      );
      await app.press("Alt", key);
      await waitFor(
        () =>
          execute(
            `return document.querySelector("[data-view='${view}']").getAttribute("aria-current") === "page"`,
          ),
        `view ${view}`,
      );
    },
    screenshot: async (name) => {
      mkdirSync(SHOTS, { recursive: true });
      await sleep(900); // Let the 700 ms depth transition finish.
      const png = await call("GET", `${s}/screenshot`);
      writeFileSync(join(SHOTS, `${name}.png`), Buffer.from(png, "base64"));
    },
    quit: async () => {
      await call("DELETE", s).catch(() => {});
      driver.kill();
      await sleep(500);
    },
  };

  await waitFor(() => execute("return document.querySelector('#root > *') !== null"), "app shell");
  return app;
}
