import type { ReactNode } from "react";

export function Page({
  title,
  actions,
  children,
}: {
  title: string;
  actions?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section className="max-w-3xl px-10 py-9">
      <header className="mb-7 flex items-baseline justify-between gap-4">
        <h1>{title}</h1>
        {actions}
      </header>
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
