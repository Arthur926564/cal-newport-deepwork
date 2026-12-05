import type { ReactNode } from "react";

export function Page({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="max-w-3xl px-10 py-9">
      <h1 className="mb-7">{title}</h1>
      {children}
    </section>
  );
}

export function ErrorNote({ message }: { message: string | undefined }) {
  if (!message) return null;
  return (
    <p role="alert" className="text-alert my-3">
      {message}
    </p>
  );
}
