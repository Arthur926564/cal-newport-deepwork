import { describe, expect, it } from "vitest";
import type { Enforcement } from "../bindings/Enforcement";
import {
  helperSentence,
  statusSentence,
  ENABLE_COMMAND,
  LOG_COMMAND,
  turnOnNext,
} from "./blocking";

const e = (
  decision: Partial<Enforcement["plan"]["decision"]>,
  sites = 3,
  apps = 1,
): Enforcement => ({
  plan: {
    decision: { active: false, reason: null, changesAt: null, inWindow: false, ...decision },
    sites: [],
    apps: [],
    siteEntries: sites,
    appEntries: apps,
  },
  helper: "connected",
  sitesBlocked: false,
  stopped: [],
  error: null,
});

describe("blocking sentences", () => {
  it("describes each state", () => {
    expect(statusSentence(e({ active: true, reason: "deepSession" }))).toBe(
      "Blocking 3 sites and 1 app during your deep session.",
    );
    expect(
      statusSentence(e({ active: true, reason: "outsideInternetWindow", changesAt: 750 }, 1, 0)),
    ).toBe("Blocking 1 site until 12:30, your next internet window.");
    expect(statusSentence(e({ inWindow: true, changesAt: 780 }))).toBe(
      "Internet window open until 13:00.",
    );
    expect(statusSentence(e({ changesAt: 480 }))).toBe(
      "Nothing is blocked. Scheduled blocking starts at 08:00.",
    );
    expect(statusSentence(e({}))).toBe(
      "Nothing is blocked. Blocking starts with your next deep session.",
    );
    expect(statusSentence(e({ active: true, reason: "deepSession" }, 0, 0))).toContain("empty");
  });

  it("explains the helper", () => {
    expect(helperSentence({ ...e({}), helper: "notInstalled" })).toContain("needs sudo");
    expect(helperSentence({ ...e({}), helper: "error", error: "refused" })).toContain("refused");
    expect(helperSentence({ ...e({}), helper: "off" })).toContain("installed but off");
    expect(helperSentence({ ...e({}), helper: "otherUser" })).toContain("another account");
  });

  it("suggests what to try after turning the helper on failed", () => {
    expect(turnOnNext("auth")?.command).toBe(ENABLE_COMMAND);
    expect(turnOnNext("failed")?.command).toBe(ENABLE_COMMAND);
    expect(turnOnNext(undefined)?.command).toBe(ENABLE_COMMAND);
    expect(turnOnNext("start")?.command).toBe(LOG_COMMAND);
    // Another account's helper, or already asking: no command would help.
    expect(turnOnNext("conflict")).toBeNull();
    expect(turnOnNext("busy")).toBeNull();
  });
});
