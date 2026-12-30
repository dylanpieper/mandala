// Underline, as `<u>text</u>`: markdown has none, and Obsidian shows this
// tag with no plugin. Found by pattern, as wikilinks are, on one line only;
// live preview hides the tags off the caret and underlines the text.
import { syntaxTree } from '@codemirror/language';
import type { EditorState } from '@codemirror/state';

// No `<u>` inside a span, so a span starts at the last opener before its
// closer: a `<u>` written in code earlier on the line never swallows a real one.
const SPAN = /<u>((?:(?!<u>)[^\n])+?)<\/u>/g;

/** Each whole `<u>…</u>` span in `text`, by offset. */
export function underlines(text: string): { from: number; to: number }[] {
  return [...text.matchAll(SPAN)].map((m) => ({ from: m.index!, to: m.index! + m[0].length }));
}

/**
 * The spans to draw in `text`, which starts at `from` in the document: only
 * where markdown reads both tags as tags, so never in code or an escape.
 * `resolve`, not `resolveInner`, so the nested HTML parse is not entered.
 */
export function drawnUnderlines(state: EditorState, from: number, text: string): { from: number; to: number }[] {
  const tree = syntaxTree(state);
  const tag = (at: number) => tree.resolve(at, 1).name === 'HTMLTag';
  return underlines(text)
    .map((u) => ({ from: from + u.from, to: from + u.to }))
    .filter((u) => tag(u.from) && tag(u.to - 4));
}
