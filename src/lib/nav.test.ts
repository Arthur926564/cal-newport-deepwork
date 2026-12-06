import { describe, expect, it } from "vitest";
import { VIEWS, viewForKey } from "./nav";

const press = (key: string, over: Partial<Parameters<typeof viewForKey>[0]> = {}) =>
  viewForKey({ key, ctrlKey: false, metaKey: false, altKey: false, target: null, ...over });

describe("viewForKey", () => {
  it("maps digits to views in sidebar order", () => {
    VIEWS.forEach((view, i) => expect(press(String(i + 1))).toBe(view.id));
  });

  it("ignores other keys, Ctrl and typing", () => {
    expect(press("0")).toBeUndefined();
    expect(press("a")).toBeUndefined();
    expect(press("1", { ctrlKey: true })).toBeUndefined();
    expect(press("1", { target: document.createElement("input") })).toBeUndefined();
  });

  it("Alt+digit works while typing, whatever the layout prints", () => {
    const input = document.createElement("textarea");
    expect(press("¡", { altKey: true, code: "Digit2", target: input })).toBe(VIEWS[1].id);
  });
});
