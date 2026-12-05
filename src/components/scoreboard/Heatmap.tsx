import type { Week } from "../../bindings/Week";
import { monthLabels, shortDate, weekdayShort } from "../../lib/scoreboard";
import { formatMinutes } from "../../lib/session";
import { useTooltip } from "./Tooltip";

const LEVEL = ["bg-heat-0", "bg-heat-1", "bg-heat-2", "bg-heat-3", "bg-heat-4"];

/** Twelve weeks of logged deep time: columns are weeks, rows are weekdays. */
export function Heatmap({ weeks }: { weeks: Week[] }) {
  const tooltip = useTooltip();
  const months = monthLabels(weeks);
  const rows = weeks[0]?.days.map((d) => weekdayShort(d.date)) ?? [];

  return (
    <div>
      <div data-chart className="relative inline-grid grid-cols-[2.5rem_auto] gap-x-2">
        <div />
        <div className="text-muted mb-1 grid h-5 grid-flow-col gap-[3px] text-xs" aria-hidden>
          {months.map((m, i) => (
            <span key={weeks[i]?.start} className="w-4 overflow-visible whitespace-nowrap">
              {m}
            </span>
          ))}
        </div>
        <div className="text-muted grid grid-rows-7 gap-[3px] text-xs" aria-hidden>
          {rows.map((r, i) => (
            <span key={r} className="h-4 leading-4">
              {i % 2 === 0 ? r : ""}
            </span>
          ))}
        </div>
        <div
          className="grid grid-flow-col grid-rows-7 gap-[3px]"
          role="img"
          aria-label={`Logged deep time over the last ${weeks.length} weeks`}
          data-testid="heatmap"
        >
          {weeks.flatMap((w) =>
            w.days.map((d) => (
              <div
                key={d.date}
                data-level={d.isFuture ? "future" : d.level}
                data-date={d.date}
                className={`size-4 rounded-[3px] ${d.isFuture ? "border-rule border border-dashed" : LEVEL[d.level]}`}
                onMouseEnter={(e) =>
                  tooltip.show(
                    e,
                    <>
                      {shortDate(d.date)}:{" "}
                      <strong>{d.isFuture ? "ahead" : formatMinutes(d.minutes)}</strong>
                    </>,
                  )
                }
                onMouseLeave={tooltip.hide}
              />
            )),
          )}
        </div>
        {tooltip.node}
      </div>
      <div className="text-muted mt-3 flex items-center gap-1.5 text-xs" aria-hidden>
        None
        {LEVEL.map((c) => (
          <span key={c} className={`size-3 rounded-[3px] ${c}`} />
        ))}
        A full day's share or more
      </div>
      <details className="mt-4">
        <summary className="text-muted cursor-pointer text-sm">Show as a table</summary>
        <table className="mt-2 text-sm">
          <thead>
            <tr className="text-muted text-left">
              <th className="pr-6 font-normal">Week of</th>
              <th className="pr-6 font-normal">Logged</th>
              <th className="font-normal">Target</th>
            </tr>
          </thead>
          <tbody>
            {weeks.toReversed().map((w) => (
              <tr key={w.start}>
                <td className="pr-6">{shortDate(w.start)}</td>
                <td className="pr-6">{formatMinutes(w.totalMinutes)}</td>
                <td>{formatMinutes(w.targetMinutes)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </details>
    </div>
  );
}
