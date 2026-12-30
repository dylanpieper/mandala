import { describe, expect, it } from 'vitest';
import { cut, linePath, pointsOfLine, readPoints, writePoints, type Point } from './erase';

const line = (n: number, step = 1): Point[] => Array.from({ length: n }, (_, i) => ({ x: i * step, y: 0, pressure: 0 }));

describe('cut', () => {
  it('leaves a stroke the circle does not reach as it is', () => {
    expect(cut(line(20), 10, 30, 4, 2)).toBeNull();
  });

  it('cuts a stroke in two where the circle crosses its middle', () => {
    const pieces = cut(line(41), 20, 0, 4, 0)!;
    expect(pieces).toHaveLength(2);
    expect(Math.max(...pieces[0].map((p) => p.x))).toBeLessThanOrEqual(16);
    expect(Math.min(...pieces[1].map((p) => p.x))).toBeGreaterThanOrEqual(24);
  });

  it('counts the stroke width, so a thick line is cut from its edge', () => {
    expect(cut(line(41), 20, 6, 4, 0)).toBeNull();
    expect(cut(line(41), 20, 6, 4, 6)).not.toBeNull();
  });

  it('cuts a long straight run that has no point inside the circle', () => {
    const two: Point[] = [{ x: 0, y: 0, pressure: 0 }, { x: 100, y: 0, pressure: 0 }];
    const pieces = cut(two, 50, 0, 5, 0)!;
    expect(pieces).toHaveLength(2);
    expect(pieces[0][0].x).toBe(0);
    expect(pieces[1][pieces[1].length - 1].x).toBe(100);
  });

  it('keeps the pressure of the points that are left', () => {
    const pts = line(41).map((p, i) => ({ ...p, pressure: i / 40 }));
    const [, right] = cut(pts, 10, 0, 3, 0)!;
    expect(right[right.length - 1].pressure).toBe(1);
  });

  it('leaves a piece it already cut alone, however the numbers round', () => {
    let seed = 7;
    const rand = () => ((seed = (seed * 16807) % 2147483647) / 2147483647) * 200;
    for (let i = 0; i < 500; i++) {
      const pts: Point[] = Array.from({ length: 12 }, () => ({ x: rand(), y: rand(), pressure: 0 }));
      const [cx, cy, r] = [rand(), rand(), 5 + rand() / 10];
      for (const p of cut(pts, cx, cy, r, 2) ?? []) expect(cut(p, cx, cy, r, 2)).toBeNull();
    }
  });

  it('rubs out the whole stroke when the circle covers it', () => {
    expect(cut(line(5), 2, 0, 10, 0)).toEqual([]);
  });
});

describe('pointsOfLine', () => {
  it('reads back the points a line was drawn through', () => {
    const pts: Point[] = [{ x: 1, y: 2, pressure: 0 }, { x: 5, y: 6, pressure: 0 }, { x: 9, y: 4, pressure: 0 }, { x: 12.5, y: 8, pressure: 0 }];
    expect(pointsOfLine(linePath(pts))).toEqual(pts);
  });

  it('reads back a dot', () => {
    expect(pointsOfLine(linePath([{ x: 3, y: 4, pressure: 0 }]))).toEqual([{ x: 3, y: 4, pressure: 0 }]);
  });

  it('gives nothing for a path drawn elsewhere', () => {
    expect(pointsOfLine('M0 0C1 1 2 2 3 3')).toBeNull();
  });
});

describe('writePoints and readPoints', () => {
  it('round-trip points with their pressure', () => {
    const pts: Point[] = [{ x: 1.25, y: 2, pressure: 0 }, { x: 3, y: 4.5, pressure: 0.62 }];
    expect(readPoints(writePoints(pts))).toEqual([{ x: 1.3, y: 2, pressure: 0 }, { x: 3, y: 4.5, pressure: 0.62 }]);
  });

  it('gives nothing for a missing or broken list', () => {
    expect(readPoints(null)).toBeNull();
    expect(readPoints('1,2 x')).toBeNull();
  });
});
