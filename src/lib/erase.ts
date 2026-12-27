// The eraser's tip (`Draw.svelte`): it rubs out the part of a stroke under
// its circle. A stroke keeps the points it was drawn through, so each piece
// that is left is drawn again from its own points and saved as its own
// `<path>`. A pen, highlighter or pencil path is read back from its `d`;
// a brush outline cannot be, so it keeps its points in `data-points`.

export type Point = { x: number; y: number; pressure: number };

const f = (n: number) => Math.round(n * 10) / 10;

/** A smooth path through the points: quadratic curves between midpoints. */
export function linePath(p: Point[]): string {
  if (p.length === 1) return `M${f(p[0].x)} ${f(p[0].y)}l0.1 0`;
  let d = `M${f(p[0].x)} ${f(p[0].y)}`;
  for (let i = 1; i < p.length - 1; i++) {
    d += `Q${f(p[i].x)} ${f(p[i].y)} ${f((p[i].x + p[i + 1].x) / 2)} ${f((p[i].y + p[i + 1].y) / 2)}`;
  }
  const last = p[p.length - 1];
  return `${d}L${f(last.x)} ${f(last.y)}`;
}

const N = '(-?\\d+(?:\\.\\d+)?)';
const DOT = new RegExp(`^M${N} ${N}l0\\.1 0$`);
const LINE = new RegExp(`^M${N} ${N}((?:Q${N} ${N} ${N} ${N})*)L${N} ${N}$`);
const CURVE = new RegExp(`Q${N} ${N} ${N} ${N}`, 'g');

/** The points a `linePath` was drawn through, or null for a path drawn some other way. */
export function pointsOfLine(d: string): Point[] | null {
  const pt = (x: string, y: string): Point => ({ x: Number(x), y: Number(y), pressure: 0 });
  const dot = DOT.exec(d);
  if (dot) return [pt(dot[1], dot[2])];
  const m = LINE.exec(d);
  if (!m) return null;
  const mid = [...m[3].matchAll(CURVE)].map((q) => pt(q[1], q[2]));
  return [pt(m[1], m[2]), ...mid, pt(m[m.length - 2], m[m.length - 1])];
}

/** Points as `x,y` or `x,y,pressure`, for a brush path's `data-points`. */
export function writePoints(points: Point[]): string {
  return points.map((p) => (p.pressure ? `${f(p.x)},${f(p.y)},${Math.round(p.pressure * 100) / 100}` : `${f(p.x)},${f(p.y)}`)).join(' ');
}

export function readPoints(text: string | null): Point[] | null {
  if (!text) return null;
  const out: Point[] = [];
  for (const part of text.trim().split(/\s+/)) {
    const n = part.split(',').map(Number);
    if ((n.length !== 2 && n.length !== 3) || n.some((v) => !Number.isFinite(v))) return null;
    out.push({ x: n[0], y: n[1], pressure: n[2] ?? 0 });
  }
  return out.length ? out : null;
}

/**
 * The stroke through `points`, rubbed out where it comes within `r` (plus half
 * its `width`) of (x, y). Gives the pieces left, each of two points or more
 * (none when all of it went), or null when the circle does not touch it.
 */
export function cut(points: Point[], x: number, y: number, r: number, width: number): Point[][] | null {
  const reach = r + width / 2;
  if (points.length === 1) return Math.hypot(points[0].x - x, points[0].y - y) < reach ? [] : null;
  const lerp = (a: Point, b: Point, t: number): Point => ({
    x: a.x + (b.x - a.x) * t,
    y: a.y + (b.y - a.y) * t,
    pressure: a.pressure + (b.pressure - a.pressure) * t,
  });
  const pieces: Point[][] = [];
  let piece: Point[] = [];
  let touched = false;
  const close = () => {
    if (piece.length >= 2) pieces.push(piece);
    piece = [];
  };
  for (let i = 0; i < points.length - 1; i++) {
    const a = points[i];
    const b = points[i + 1];
    // Where along a→b the segment is inside the circle: |a + t(b - a) - c| < reach.
    const dx = b.x - a.x;
    const dy = b.y - a.y;
    const ax = a.x - x;
    const ay = a.y - y;
    const qa = dx * dx + dy * dy;
    const qb = 2 * (ax * dx + ay * dy);
    const qc = ax * ax + ay * ay - reach * reach;
    const disc = qb * qb - 4 * qa * qc;
    let t1 = 1;
    let t2 = 0;
    if (qa === 0) {
      if (qc < -1e-6) [t1, t2] = [0, 1];
    } else if (disc > 0) {
      t1 = (-qb - Math.sqrt(disc)) / (2 * qa);
      t2 = (-qb + Math.sqrt(disc)) / (2 * qa);
    }
    // A cut end lies on the circle, give or take rounding: a touch shorter than
    // a hair (in sheet units) is no touch, so a piece is never cut again in place.
    const inside = (Math.min(t2, 1) - Math.max(t1, 0)) * Math.sqrt(qa || 1);
    if (inside <= 1e-6) {
      if (!piece.length) piece.push(a);
      piece.push(b);
      continue;
    }
    touched = true;
    if (t1 > 0) {
      if (!piece.length) piece.push(a);
      piece.push(lerp(a, b, t1));
    }
    close();
    if (t2 < 1) piece = [lerp(a, b, t2), b];
  }
  if (!touched) return null;
  close();
  return pieces;
}
