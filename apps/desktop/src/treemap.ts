// Squarified treemap layout (Bruls, Huizing, van Wijk). No dependency: about 40 lines.
export type Rect = { x: number; y: number; w: number; h: number };

/** `values` must be > 0 and sorted biggest first. Returns one rect per value, same order. */
export function squarify(values: number[], r: Rect): Rect[] {
  const total = values.reduce((a, b) => a + b, 0);
  if (!total || r.w <= 0 || r.h <= 0) return values.map(() => ({ ...r, w: 0, h: 0 }));
  const scale = (r.w * r.h) / total;
  const areas = values.map((v) => v * scale);
  const out: Rect[] = [];
  let { x, y, w, h } = r;
  let i = 0;
  // Worst aspect ratio of a row laid along a side of length `side`.
  const worst = (s: number, max: number, min: number, side: number) =>
    Math.max((side * side * max) / (s * s), (s * s) / (side * side * min));
  while (i < areas.length) {
    const side = Math.min(w, h);
    let j = i + 1;
    let s = areas[i];
    while (j < areas.length) {
      const ns = s + areas[j];
      if (worst(ns, areas[i], areas[j], side) > worst(s, areas[i], areas[j - 1], side)) break;
      s = ns;
      j++;
    }
    if (w >= h) {
      const cw = s / h;
      let yy = y;
      for (let k = i; k < j; k++) {
        const hh = areas[k] / cw;
        out.push({ x, y: yy, w: cw, h: hh });
        yy += hh;
      }
      x += cw;
      w -= cw;
    } else {
      const rh = s / w;
      let xx = x;
      for (let k = i; k < j; k++) {
        const ww = areas[k] / rh;
        out.push({ x: xx, y, w: ww, h: rh });
        xx += ww;
      }
      y += rh;
      h -= rh;
    }
    i = j;
  }
  return out;
}
