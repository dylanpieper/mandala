import { describe, expect, it } from 'vitest';
import { ago, newestFirst, reasonIcon } from './dustlist';

describe('the restore list', () => {
  it('puts what left last at the top', () => {
    const d = [
      { id: 'a', at: '2026-12-29T08:00:00Z' },
      { id: 'b', at: '2026-12-29T10:00:00Z' },
      { id: 'c', at: '2026-12-29T09:00:00Z' },
    ];
    expect(newestFirst(d).map((x) => x.id)).toEqual(['b', 'c', 'a']);
    expect(d[0].id).toBe('a');
  });

  it('shows why each note left as an icon', () => {
    expect(reasonIcon('swept')).toBe('broom');
    expect(reasonIcon('deleted')).toBe('wind');
    expect(reasonIcon('combined')).toBe('commit');
    expect(reasonIcon('merged')).toBe('commit');
  });
});

describe('how long ago it left', () => {
  const now = new Date('2026-12-29T12:00:00Z');
  it('counts minutes, then hours', () => {
    expect(ago('2026-12-29T11:59:40Z', now)).toBe('now');
    expect(ago('2026-12-29T11:58:00Z', now)).toBe('2m');
    expect(ago('2026-12-29T11:00:30Z', now)).toBe('59m');
    expect(ago('2026-12-29T11:00:00Z', now)).toBe('1h');
    expect(ago('2026-12-29T06:50:00Z', now)).toBe('5h');
  });
});
