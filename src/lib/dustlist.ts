// The restore list in the mandala view: the day's dust, newest first, each
// with an icon for why it left.
import type { Settled } from './types';

/** What left last comes first. Returns a new array. */
export function newestFirst<T extends { at: string }>(dust: T[]): T[] {
  return [...dust].sort((a, b) => Date.parse(b.at) - Date.parse(a.at));
}

/** Swept is the broom, let go is the wind, and a note folded into another is the join. */
export function reasonIcon(reason: Settled['reason']): 'broom' | 'wind' | 'commit' {
  if (reason === 'swept') return 'broom';
  if (reason === 'deleted') return 'wind';
  return 'commit';
}

/** Time since it left, short: "now", then whole minutes, then whole hours. */
export function ago(iso: string, now: Date = new Date()): string {
  const min = Math.floor((now.getTime() - Date.parse(iso)) / 60_000);
  if (min < 1) return 'now';
  if (min < 60) return `${min}m`;
  return `${Math.floor(min / 60)}h`;
}
