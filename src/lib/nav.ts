export const VIEWS = [
  { id: "focus", label: "Focus" },
  { id: "settings", label: "Settings" },
] as const;

export type ViewId = (typeof VIEWS)[number]["id"];

interface KeyLike {
  key: string;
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

/** Bare digits switch views, unless the user is typing. */
export function viewForKey(event: KeyLike): ViewId | undefined {
  if (event.ctrlKey || event.metaKey || event.altKey || isTyping(event.target)) return undefined;
  if (!/^[1-9]$/.test(event.key)) return undefined;
  return VIEWS[Number(event.key) - 1]?.id;
}
