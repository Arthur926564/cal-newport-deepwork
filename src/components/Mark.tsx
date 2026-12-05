/** The app's mark: three strokes, each deeper and shorter, like going under. */
export function Mark() {
  return (
    <svg viewBox="0 0 24 24" className="mt-[3px] size-4 shrink-0" aria-hidden>
      <g strokeLinecap="round" strokeWidth="2.6" fill="none">
        <path d="M4 6.5h16" className="stroke-shallow" />
        <path d="M6.5 12h11" className="stroke-deep opacity-70" />
        <path d="M9 17.5h6" className="stroke-deep" />
      </g>
    </svg>
  );
}
