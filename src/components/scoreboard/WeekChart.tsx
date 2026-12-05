import type { Week } from "../../bindings/Week";
import { progress, shortDate, weekdayShort } from "../../lib/scoreboard";
import { formatMinutes } from "../../lib/session";
import { useTooltip } from "./Tooltip";

const BAR_AREA = 132; // px

/** This week's logged hours: the total against the target, then each day. */
export function WeekChart({
  week,
  today,
  past = false,
}: {
  week: Week;
  today: string;
  /** A finished week: say how it ended rather than what is left. */
  past?: boolean;
}) {
  const tooltip = useTooltip();
  const max = Math.max(60, ...week.days.map((d) => d.minutes), week.targetMinutes / 5);
  const share = week.targetMinutes / 5;
  const left = week.targetMinutes - week.totalMinutes;

  return (
    <div data-chart className="relative">
      <p className="text-4xl font-light tracking-tight" data-testid="week-total">
        {formatMinutes(week.totalMinutes)}
        <span className="text-muted text-xl"> of {formatMinutes(week.targetMinutes)}</span>
      </p>
      <div
        className="bg-heat-0 mt-4 h-2 overflow-hidden rounded-full"
        role="meter"
        aria-label="Weekly target"
        aria-valuemin={0}
        aria-valuemax={week.targetMinutes}
        aria-valuenow={week.totalMinutes}
      >
        <div
          className="bg-deep h-full rounded-full"
          style={{ width: `${progress(week.totalMinutes, week.targetMinutes) * 100}%` }}
        />
      </div>
      <p className="text-muted mt-2">
        {left <= 0
          ? "Target reached"
          : past
            ? `${formatMinutes(left)} short of the target`
            : `${formatMinutes(left)} to go this week`}
      </p>

      <div
        className="relative mt-8 grid grid-cols-7 gap-3"
        aria-label="Logged deep time per day"
        role="list"
      >
        <div
          className="border-muted/60 pointer-events-none absolute right-0 left-0 border-t border-dashed"
          style={{ bottom: 28 + (share / max) * BAR_AREA }}
          aria-hidden
        >
          <span className="text-muted bg-paper absolute -top-2.5 right-0 pl-1.5 text-xs">
            even share {formatMinutes(Math.round(share))}
          </span>
        </div>
        {week.days.map((day) => (
          <div
            key={day.date}
            role="listitem"
            aria-label={`${shortDate(day.date)}: ${formatMinutes(day.minutes)}`}
            className="flex flex-col items-center gap-1.5"
            onMouseEnter={(e) =>
              tooltip.show(
                e,
                <>
                  {shortDate(day.date)}: <strong>{formatMinutes(day.minutes)}</strong>
                </>,
              )
            }
            onMouseLeave={tooltip.hide}
          >
            <div className="flex w-full items-end justify-center" style={{ height: BAR_AREA }}>
              <div
                className={`w-full max-w-9 rounded-t ${day.minutes > 0 ? "bg-deep" : ""}`}
                style={{
                  height: day.minutes > 0 ? Math.max(3, (day.minutes / max) * BAR_AREA) : 0,
                }}
              />
            </div>
            <div className="border-rule w-full border-t" />
            <span
              className={`text-sm ${day.date === today ? "text-ink font-semibold" : "text-muted"} ${day.isFuture ? "opacity-60" : ""}`}
            >
              {weekdayShort(day.date)}
            </span>
          </div>
        ))}
      </div>
      {tooltip.node}
    </div>
  );
}
