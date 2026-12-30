import { describe, expect, it } from 'vitest';
import { placeBelow } from './popover';

const card = { width: 160, height: 180 };
const view = { width: 1000, height: 800 };

describe('placeBelow', () => {
  it('lines up with the button right edge, 8px below', () => {
    expect(placeBelow({ left: 600, right: 632, bottom: 100 }, card, view)).toEqual({ left: 472, top: 108 });
  });
  it('stays 8px inside the left edge', () => {
    expect(placeBelow({ left: 20, right: 52, bottom: 100 }, card, view).left).toBe(8);
  });
  it('stays 8px inside the right edge', () => {
    expect(placeBelow({ left: 990, right: 1100, bottom: 100 }, card, view).left).toBe(832);
  });
  it('starts at the margin when the window is narrower than the card', () => {
    expect(placeBelow({ left: 20, right: 52, bottom: 100 }, card, { width: 120, height: 800 }).left).toBe(8);
  });
});
