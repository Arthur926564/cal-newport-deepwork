import type { Enforcement } from "../bindings/Enforcement";
import { clockLabel } from "./timeline";

const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;

/** One plain sentence saying what is blocked now and until when. */
export function statusSentence(e: Enforcement): string {
  const { decision, siteEntries, appEntries } = e.plan;
  const what = [
    siteEntries > 0 ? plural(siteEntries, "site") : "",
    appEntries > 0 ? plural(appEntries, "app") : "",
  ]
    .filter(Boolean)
    .join(" and ");
  if (decision.active) {
    if (!what) return "Blocking is on, but your blocklist is empty.";
    if (decision.reason === "deepSession") return `Blocking ${what} during your deep session.`;
    return `Blocking ${what} until ${clockLabel(decision.changesAt ?? 0)}, your next internet window.`;
  }
  if (decision.inWindow) {
    return `Internet window open until ${clockLabel(decision.changesAt ?? 0)}.`;
  }
  if (decision.changesAt !== null) {
    return `Nothing is blocked. Scheduled blocking starts at ${clockLabel(decision.changesAt)}.`;
  }
  return "Nothing is blocked. Blocking starts with your next deep session.";
}

export function helperSentence(e: Enforcement): string {
  switch (e.helper) {
    case "connected":
      return "Site blocking helper connected.";
    case "dryRun":
      return "Dry run: blocking actions are logged, nothing is changed.";
    case "notInstalled":
      return "Sites can't be blocked until the helper is installed (once, needs sudo). Apps are blocked either way.";
    case "off":
      return "Site blocking is installed but off. Apps are blocked either way.";
    case "otherUser":
      return "Site blocking is in use by another account on this computer. Apps are blocked either way.";
    case "error":
      return `The site blocking helper reported a problem${e.error ? `: ${e.error}` : "."}`;
  }
}

export const ENABLE_COMMAND = "sudo systemctl enable --now cloister-blockd@$(id -u).service";
export const LOG_COMMAND = "journalctl -u cloister-blockd@$(id -u).service";

/** After "Turn on site blocking" failed: what to try next, by the error's kind. */
export function turnOnNext(kind: string | undefined): { hint: string; command: string } | null {
  switch (kind) {
    case "start":
      return { hint: "The helper didn't start. Its log says why:", command: LOG_COMMAND };
    case "conflict":
    case "busy":
      return null;
    default:
      return { hint: "You can turn it on from a terminal instead:", command: ENABLE_COMMAND };
  }
}
