import { describe, expect, it } from "vitest";
import { addDays, describeRule, endsOnForWeeks, isoWeekday, weeksBetween } from "./recurring";

describe("weekly repeat helpers", () => {
  it("knows the ISO weekday", () => {
    expect(isoWeekday("2026-12-07")).toBe(1);
    expect(isoWeekday("2026-12-08")).toBe(2);
    expect(isoWeekday("2026-12-13")).toBe(7);
  });

  it("turns weeks into a last day and back", () => {
    expect(addDays("2026-12-31", 1)).toBe("2027-01-01");
    expect(endsOnForWeeks("2026-12-08", 1)).toBe("2026-12-14");
    expect(endsOnForWeeks("2026-12-08", 14)).toBe("2027-03-15");
    expect(weeksBetween("2026-12-08", "2027-03-15")).toBe(14);
    expect(weeksBetween("2026-12-08", "2026-12-08")).toBe(1);
    expect(weeksBetween("2026-12-08", "2026-12-22")).toBe(3);
  });

  it("describes a rule in words", () => {
    expect(describeRule({ weekdays: [2], endsOn: "2026-12-22" })).toBe(
      "Every Tue, until Tue 22 Dec",
    );
    expect(describeRule({ weekdays: [4, 2], endsOn: null })).toBe("Every Tue and Thu");
    // 14 weeks from a Sunday end on a Saturday: name the last Sunday.
    expect(describeRule({ weekdays: [7], endsOn: "2027-03-13" })).toBe(
      "Every Sun, until Sun 7 Mar",
    );
    expect(describeRule({ weekdays: [2, 4], endsOn: "2026-12-20" })).toBe(
      "Every Tue and Thu, until Thu 17 Dec",
    );
    expect(describeRule({ weekdays: [1, 3, 5], endsOn: null })).toBe("Every Mon, Wed and Fri");
    expect(describeRule({ weekdays: [1, 2, 3, 4, 5], endsOn: null })).toBe("Every weekday");
    expect(describeRule({ weekdays: [1, 2, 3, 4, 5, 6, 7], endsOn: null })).toBe("Every day");
  });
});
