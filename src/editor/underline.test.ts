import { describe, expect, it } from 'vitest';
import { underlines } from './underline';

describe('underlines', () => {
  it('finds each <u> span on a line', () => {
    expect(underlines('a <u>b</u> c <u>d</u>')).toEqual([
      { from: 2, to: 10 },
      { from: 13, to: 21 },
    ]);
  });
  it('leaves an unclosed, empty or uppercase tag as text', () => {
    expect(underlines('a <u>b')).toEqual([]);
    expect(underlines('<u></u>')).toEqual([]);
    expect(underlines('<U>b</U>')).toEqual([]);
  });
  it('never runs across lines', () => {
    expect(underlines('<u>a\nb</u>')).toEqual([]);
  });
});
