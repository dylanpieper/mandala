import { describe, expect, it } from 'vitest';
import { MENU, menuEnabled, menuItem } from './menu';

const items = MENU.flatMap((g) => g.items);
const keep = items.find((i) => i.action === 'keep')!;

describe('MENU', () => {
  it('holds what makes, keeps, lets go or leaves, and nothing else', () => {
    expect(items.filter((i) => i.hold).map((i) => i.action).sort()).toEqual(['keep', 'letGo', 'new', 'vault']);
  });

  it('lists each action once, with its own keys', () => {
    expect(new Set(items.map((i) => i.action)).size).toBe(items.length);
    expect(new Set(items.map((i) => i.keys)).size).toBe(items.length);
  });

  it('needs an open note to find, draw or format', () => {
    const none = { open: false, sand: false, stone: false };
    expect(menuEnabled('find', none)).toBe(false);
    expect(menuEnabled('bold', none)).toBe(false);
    expect(menuEnabled('underline', none)).toBe(false);
    expect(menuEnabled('underline', { open: true, sand: false, stone: false })).toBe(true);
    expect(menuEnabled('source', none)).toBe(false);
    expect(menuEnabled('new', none)).toBe(true);
    expect(menuEnabled('mandala', none)).toBe(true);
  });

  it('sets sand in stone', () => {
    const sand = { open: true, sand: true, stone: false };
    expect(menuItem(keep, sand)).toMatchObject({ label: 'Set in stone', hold: 'stone' });
    expect(menuEnabled('keep', sand)).toBe(true);
  });

  it('offers stone a return to sand, held in sand', () => {
    const stone = { open: true, sand: false, stone: true };
    expect(menuItem(keep, stone)).toMatchObject({ label: 'Return to sand', hold: 'sand' });
    expect(menuEnabled('keep', stone)).toBe(true);
  });

  it('keeps Set in stone, faint, for a note in neither', () => {
    const elsewhere = { open: true, sand: false, stone: false };
    expect(menuItem(keep, elsewhere)).toMatchObject({ label: 'Set in stone', hold: 'stone' });
    expect(menuEnabled('keep', elsewhere)).toBe(false);
    expect(menuEnabled('keep', { open: false, sand: false, stone: false })).toBe(false);
  });
});
