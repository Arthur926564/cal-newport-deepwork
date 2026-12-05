export const VIEWS = [
  { id: "focus", label: "Focus" },
  { id: "plan", label: "Plan" },
  { id: "scoreboard", label: "Scoreboard" },
  { id: "shutdown", label: "Shutdown" },
  { id: "review", label: "Weekly review" },
  { id: "blocking", label: "Blocking" },
  { id: "settings", label: "Settings" },
] as const;

export type ViewId = (typeof VIEWS)[number]["id"];

interface KeyLike {
  key: string;
  code?: string;
  ctrlKey: boolean;
  metaKey: boolean;
  altKey: boolean;
  target: EventTarget | null;
}

export function isTyping(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLElement &&
    (target.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName))
  );
}

/** Digits switch views when not typing; Alt+digit switches from anywhere. */
export function viewForKey(event: KeyLike): ViewId | undefined {
  if (event.ctrlKey || event.metaKey) return undefined;
  if (!event.altKey && isTyping(event.target)) return undefined;
  // With Alt held, `key` may be a layout-specific symbol; `code` is stable.
  const digit = /^Digit([1-9])$/.exec(event.code ?? "")?.[1] ?? /^[1-9]$/.exec(event.key)?.[0];
  if (!digit) return undefined;
  return VIEWS[Number(digit) - 1]?.id;
}
