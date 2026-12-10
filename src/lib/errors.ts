/** Backend commands reject with `{ kind, message }`; anything else is a bug worth showing. */
export function errorMessage(error: unknown): string {
  if (typeof error === "object" && error !== null && "message" in error) {
    return String(error.message);
  }
  return String(error);
}

/** The `kind` of a backend rejection, if it has one. */
export function errorKind(error: unknown): string | undefined {
  if (typeof error === "object" && error !== null && "kind" in error) {
    return String(error.kind);
  }
  return undefined;
}
