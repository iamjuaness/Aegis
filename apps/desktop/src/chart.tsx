import { PointerEvent, useLayoutEffect, useRef, useState } from "react";
import { fmtBytes } from "./i18n";
import { useT } from "./store";

const PAD = { l: 58, r: 14, t: 10, b: 24 };
type Series = { name: string; color: string; pts: [number, number][] };

/** Round step for about `n` grid lines, in powers of two of the byte units. */
const step = (max: number, n: number) => {
  const unit = 2 ** (10 * Math.floor(Math.log2(Math.max(max, 1)) / 10));
  const raw = max / unit / n;
  const mag = 10 ** Math.floor(Math.log10(raw));
  return ([1, 2, 5, 10].find((m) => m * mag >= raw) ?? 10) * mag * unit;
};

/** Sizes over time: `[seconds, bytes]`. The pointer shows the values of the nearest point. */
export function LineChart({ series, label, height = 180 }: { series: Series[]; label: string; height?: number }) {
  const { lang } = useT();
  const ref = useRef<HTMLDivElement>(null);
  const [w, setW] = useState(0);
  const [at, setAt] = useState<number | null>(null);
  useLayoutEffect(() => {
    const ro = new ResizeObserver(([e]) => setW(e.contentRect.width));
    ro.observe(ref.current!);
    return () => ro.disconnect();
  }, []);
  const times = [...new Set(series.flatMap((s) => s.pts.map((p) => p[0])))].sort((a, b) => a - b);
  const top = Math.max(1, ...series.flatMap((s) => s.pts.map((p) => p[1])));
  const gap = step(top, 3);
  const max = Math.ceil(top / gap) * gap;
  const [t0, t1] = [times[0], times[times.length - 1]];
  const x = (t: number) => PAD.l + (t1 === t0 ? 0.5 : (t - t0) / (t1 - t0)) * (w - PAD.l - PAD.r);
  const y = (v: number) => height - PAD.b - (v / max) * (height - PAD.t - PAD.b);
  const day = (s: number, long = false) => new Date(s * 1000).toLocaleDateString(lang, long ? { dateStyle: "medium" } : { day: "numeric", month: "short" });
  const move = (e: PointerEvent) => {
    const px = e.clientX - ref.current!.getBoundingClientRect().left;
    setAt(times.reduce((a, t) => (Math.abs(x(t) - px) < Math.abs(x(a) - px) ? t : a), times[0]));
  };
  const grid = Array.from({ length: Math.round(max / gap) + 1 }, (_, i) => i * gap);
  return (
    <figure className="chart">
      {series.length > 1 && (
        <figcaption className="legend">
          {series.map((s) => (
            <span key={s.name}>
              <i style={{ background: s.color }} /> {s.name}
            </span>
          ))}
        </figcaption>
      )}
      <div ref={ref} onPointerMove={move} onPointerLeave={() => setAt(null)} style={{ height }}>
        {w > 0 && times.length > 0 && (
          <svg width={w} height={height} role="img" aria-label={label}>
            {grid.map((g) => (
              <g key={g}>
                <line x1={PAD.l} x2={w - PAD.r} y1={y(g)} y2={y(g)} className="gridline" />
                <text x={PAD.l - 8} y={y(g) + 4} textAnchor="end">
                  {fmtBytes(g, lang)}
                </text>
              </g>
            ))}
            <text x={x(t0)} y={height - 6} textAnchor={t0 === t1 ? "middle" : "start"}>
              {day(t0)}
            </text>
            {t0 !== t1 && (
              <text x={x(t1)} y={height - 6} textAnchor="end">
                {day(t1)}
              </text>
            )}
            {at !== null && <line x1={x(at)} x2={x(at)} y1={PAD.t} y2={height - PAD.b} className="cross" />}
            {series.map((s) => (
              <g key={s.name}>
                {series.length === 1 && s.pts.length > 1 && (
                  <polygon
                    fill={s.color}
                    opacity={0.1}
                    points={[`${x(s.pts[0][0])},${y(0)}`, ...s.pts.map((p) => `${x(p[0])},${y(p[1])}`), `${x(s.pts[s.pts.length - 1][0])},${y(0)}`].join(" ")}
                  />
                )}
                <polyline fill="none" stroke={s.color} strokeWidth={2} strokeLinejoin="round" strokeLinecap="round" points={s.pts.map((p) => `${x(p[0])},${y(p[1])}`).join(" ")} />
                {s.pts.map((p, i) => (i === s.pts.length - 1 || p[0] === at) && <circle key={i} cx={x(p[0])} cy={y(p[1])} r={4.5} fill={s.color} className="dot" />)}
              </g>
            ))}
          </svg>
        )}
        {at !== null && (
          <div className="tip" style={{ left: Math.min(Math.max(x(at), 90), w - 90) }}>
            <div className="muted">{day(at, true)}</div>
            {series.map((s) => {
              const p = s.pts.find((q) => q[0] === at);
              return (
                p && (
                  <div key={s.name}>
                    <i style={{ background: s.color }} /> {s.name} <b>{fmtBytes(p[1], lang)}</b>
                  </div>
                )
              );
            })}
          </div>
        )}
      </div>
    </figure>
  );
}
