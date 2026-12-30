// The lifespan a new note gets in one click (New note, ⌘N): this Mac's
// preference (localStorage), not the vault's. It is set in the New note
// menu's Default row, and is a breath until then.
import { LIVES } from './lives';
import type { Life } from './types';

const KEY = 'mandala.new-life';
const FIRST: Life = 'breath';

/** The stored value as a lifespan; anything else is a breath. */
export function readNewLife(raw: string | null): Life {
  try {
    const life = JSON.parse(raw ?? 'null');
    return LIVES.some((l) => l.life === life) ? life : FIRST;
  } catch {
    return FIRST;
  }
}

export const newLife = $state<{ life: Life }>({ life: readNewLife(globalThis.localStorage?.getItem(KEY) ?? null) });

export function setNewLife(life: Life) {
  newLife.life = life;
  globalThis.localStorage?.setItem(KEY, JSON.stringify(life));
}
