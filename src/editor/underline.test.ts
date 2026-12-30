import { describe, expect, it } from 'vitest';
import { markdown, markdownLanguage } from '@codemirror/lang-markdown';
import { ensureSyntaxTree } from '@codemirror/language';
import { EditorState } from '@codemirror/state';
import { drawnUnderlines, underlines } from './underline';

function drawn(doc: string) {
  const state = EditorState.create({ doc, extensions: [markdown({ base: markdownLanguage })] });
  ensureSyntaxTree(state, doc.length);
  return drawnUnderlines(state, 0, doc);
}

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
  it('starts a span at the last opener before its closer', () => {
    expect(underlines('Use `<u>` for <u>real</u>')).toEqual([{ from: 14, to: 25 }]);
  });
});

describe('drawnUnderlines', () => {
  it('draws a span whose tags markdown reads as tags', () => {
    expect(drawn('One <u>word</u> here')).toEqual([{ from: 4, to: 15 }]);
  });
  it('draws a real span after a tag written in code', () => {
    expect(drawn('Use `<u>` for <u>real</u>')).toEqual([{ from: 14, to: 25 }]);
  });
  it('never draws a span with a tag in code', () => {
    expect(drawn('`<u>x</u>`')).toEqual([]);
    expect(drawn('a <u>b `</u>` c</u>')).toEqual([]);
  });
});
