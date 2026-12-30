import { describe, expect, it } from 'vitest';
import { readNewLife } from './newlife.svelte';

describe('the default lifespan for a new note', () => {
  it('is a breath until one is chosen', () => {
    expect(readNewLife(null)).toBe('breath');
  });

  it('keeps the lifespan that was chosen', () => {
    expect(readNewLife('"quarter"')).toBe('quarter');
  });

  it('falls back to a breath for anything that is not a lifespan', () => {
    expect(readNewLife('"moon"')).toBe('breath');
    expect(readNewLife('{oops')).toBe('breath');
    expect(readNewLife('3')).toBe('breath');
  });
});
