import { useState, type ReactNode } from "react";

export interface Tip {
  x: number;
  y: number;
  content: ReactNode;
}

/** One tooltip per chart, positioned over the hovered mark (coordinates relative to the chart). */
export function useTooltip() {
  const [tip, setTip] = useState<Tip>();
  const show = (event: React.MouseEvent<HTMLElement>, content: ReactNode) => {
    const mark = event.currentTarget.getBoundingClientRect();
    const box = event.currentTarget.closest("[data-chart]")?.getBoundingClientRect();
    if (!box) return;
    setTip({ x: mark.left - box.left + mark.width / 2, y: mark.top - box.top, content });
  };
  const hide = () => setTip(undefined);
  const node = tip && (
    <div
      role="tooltip"
      className="bg-ink text-paper pointer-events-none absolute z-10 -translate-x-1/2 -translate-y-full rounded-md px-2.5 py-1.5 text-sm whitespace-nowrap shadow-sm"
      style={{ left: tip.x, top: tip.y - 6 }}
    >
      {tip.content}
    </div>
  );
  return { show, hide, node };
}
