import { describe, expect, it } from "vitest";
import { changeSentence, groupLabel, skippedSentence } from "./calendar";

const none = { allDay: 0, cancelled: 0, noLength: 0, tooLong: 0, unreadable: 0 };

describe("timetable sentences", () => {
  it("labels a group of lectures", () => {
    const g = { weekday: 1, startMin: 555, endMin: 660, title: "Algorithms · BC 01", count: 13 };
    expect(groupLabel(g)).toBe("Mon 09:15–11:00 Algorithms · BC 01 ×13");
    expect(groupLabel({ ...g, weekday: 7, count: 1, startMin: 1470, endMin: 1530 })).toBe(
      "Sun 00:30–01:30 Algorithms · BC 01",
    );
  });

  it("says what was left out", () => {
    expect(skippedSentence(none)).toBe("");
    expect(skippedSentence({ ...none, allDay: 2 })).toBe("Left out: 2 all-day events.");
    expect(skippedSentence({ ...none, allDay: 1, cancelled: 3, tooLong: 1 })).toBe(
      "Left out: 1 all-day event, 3 cancelled events and 1 event that runs past the end of your day.",
    );
  });

  it("says what an update changes", () => {
    expect(changeSentence({ added: 0, removed: 0, changed: 0 })).toBe(
      "Nothing changes from today on.",
    );
    expect(changeSentence({ added: 3, removed: 1, changed: 2 })).toBe(
      "From today on: 3 added, 1 removed, 2 moved or renamed.",
    );
  });
});
