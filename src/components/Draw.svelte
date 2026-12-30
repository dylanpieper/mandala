<script lang="ts">
  // A sheet to draw on, over the page. Saved as SVG beside the notes, so
  // Obsidian shows it with no plugin; each stroke is one `<path>`, so a
  // drawing opens again to change. Any pen color and size, a sheet color
  // (or none), an eraser that rubs out part of a stroke or lifts it whole,
  // ⌘Z to undo. Done saves,
  // Esc leaves it as it was.
  import { onDestroy, onMount } from 'svelte';
  import { fade } from 'svelte/transition';
  import { readPicture, savePicture } from '../lib/api';
  import { modHeld } from '../lib/keys';
  import { hold } from '../lib/hold';
  import { stampedName } from '../editor/pictures';
  import Icon from './Icon.svelte';
  import { TIPS, brushPath, type Tip } from '../lib/tips';
  import { cut, linePath, pointsOfLine, readPoints, writePoints, type Point } from '../lib/erase';

  let {
    name,
    onDone,
    onCancel,
    onDelete,
  }: { name: string | null; onDone: (name: string, isNew: boolean) => void; onCancel: () => void; onDelete: (name: string) => void } = $props();

  // A stroke and its tip. A brush stroke's `d` is a filled outline; the rest are lines.
  // `points` are the hand's, so the eraser's tip can cut it; null for a path
  // drawn elsewhere, or a brush saved before points were kept: those lift whole.
  type Stroke = { d: string; color: string; width: number; tip: Tip; points: Point[] | null };

  const INKS = [
    { label: 'Bone', color: '#ece6da' },
    { label: 'Sand', color: '#d9ae6c' },
    { label: 'Stone', color: '#a9bcc6' },
    { label: 'Vermilion', color: '#d9653f' },
  ];
  const PEN = 2.5;
  /** The sheet's ground when none is chosen: drawn on screen, not saved. */
  const BARE = '#18171b';

  let host: HTMLDivElement;
  let canvas: HTMLCanvasElement;
  let tools: HTMLDivElement | undefined;
  // The page under the sheet changes size when a rail opens or shuts, and with the window.
  let observer: ResizeObserver | undefined;
  let rect = $state({ left: 0, top: 0, width: 0, height: 0 });
  let sheet = $state({ w: 800, h: 500 });
  let scale = $state(1);
  let strokes = $state<Stroke[]>([]);
  let undo: Stroke[][] = [];
  let ink = $state(INKS[0].color);
  let size = $state(PEN);
  // The sheet's color, saved as a rect behind the strokes; null is clear.
  let ground = $state<string | null>(null);
  let erasing = $state(false);
  // The eraser's tip rubs out what is under its circle; `whole` lifts each stroke it touches.
  let whole = $state(false);
  // Where the eraser's circle is, while the pointer is over the sheet.
  let ring = $state<[number, number] | null>(null);
  let erasedFrom: [number, number] | null = null;
  /** The eraser's radius on the sheet: it follows the pen size. */
  const reach = () => size * 2 + 4;
  let saving = $state(false);
  let tip = $state<Tip>('pen');
  const TIP_NAMES: { tip: Tip; label: string }[] = [
    { tip: 'pen', label: 'Pen' },
    { tip: 'brush', label: 'Brush' },
    { tip: 'marker', label: 'Highlighter' },
    { tip: 'pencil', label: 'Pencil' },
  ];
  let points: Point[] | null = null;

  /** The stroke being drawn, as it will be saved. */
  function current(done = false): Stroke | null {
    if (!points) return null;
    const pts = [...points];
    if (tip === 'brush') return { d: brushPath(pts, size, done), color: ink, width: size, tip, points: pts };
    return { d: linePath(pts), color: ink, width: TIPS[tip].width(size), tip, points: pts };
  }

  /** A piece of a cut stroke, drawn again from its own points. */
  const piece = (s: Stroke, pts: Point[]): Stroke => ({ ...s, points: pts, d: s.tip === 'brush' ? brushPath(pts, s.width, true) : linePath(pts) });

  function measure() {
    const r = (host.parentElement ?? host).getBoundingClientRect();
    rect = { left: r.left, top: r.top, width: r.width, height: r.height };
    // The sheet fits the page with room for the tools below it, on one line or two.
    const below = (tools?.offsetHeight ?? 40) + 18;
    scale = Math.max(0.2, Math.min((r.width - 64) / sheet.w, (r.height - below - 64) / sheet.h, 1.6));
    const dpr = window.devicePixelRatio || 1;
    canvas.width = Math.round(sheet.w * scale * dpr);
    canvas.height = Math.round(sheet.h * scale * dpr);
    draw();
  }

  function context() {
    const ctx = canvas.getContext('2d')!;
    const dpr = window.devicePixelRatio || 1;
    ctx.setTransform(scale * dpr, 0, 0, scale * dpr, 0, 0);
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';
    return ctx;
  }

  function draw() {
    if (!canvas) return;
    const ctx = context();
    ctx.clearRect(0, 0, sheet.w, sheet.h);
    const now = current();
    for (const s of now ? [...strokes, now] : strokes) {
      const path = new Path2D(s.d);
      if (s.tip === 'brush') {
        ctx.globalAlpha = 1;
        ctx.fillStyle = s.color;
        ctx.fill(path);
        continue;
      }
      const look = TIPS[s.tip];
      ctx.globalAlpha = look.opacity;
      ctx.lineCap = look.cap;
      ctx.strokeStyle = s.color;
      ctx.lineWidth = s.width;
      ctx.stroke(path);
    }
    ctx.globalAlpha = 1;
    ctx.lineCap = 'round';
    if (erasing && !whole && ring) {
      ctx.beginPath();
      ctx.arc(ring[0], ring[1], reach(), 0, Math.PI * 2);
      ctx.strokeStyle = 'rgb(236 230 218 / 0.6)';
      ctx.lineWidth = 1 / scale;
      ctx.stroke();
    }
  }

  const at = (e: PointerEvent): [number, number] => {
    const r = canvas.getBoundingClientRect();
    return [(e.clientX - r.left) / scale, (e.clientY - r.top) / scale];
  };

  /** Whether the stroke is under the pointer. A brush stroke is a shape: touched inside it, or near its edge. */
  function touches(e: PointerEvent): (s: Stroke) => boolean {
    const ctx = context();
    const r = canvas.getBoundingClientRect();
    const dpr = window.devicePixelRatio || 1;
    const x = (e.clientX - r.left) * dpr;
    const y = (e.clientY - r.top) * dpr;
    return (s) => {
      const path = new Path2D(s.d);
      ctx.lineWidth = s.tip === 'brush' ? 14 : Math.max(14, s.width);
      return (s.tip === 'brush' && ctx.isPointInPath(path, x, y)) || ctx.isPointInStroke(path, x, y);
    };
  }

  function eraseAt(e: PointerEvent) {
    const touched = touches(e);
    if (whole) {
      const kept = strokes.filter((s) => !touched(s));
      if (kept.length !== strokes.length) strokes = kept;
      return draw();
    }
    // A quick hand leaves gaps between events, so the circle sweeps from where it last was.
    const [x, y] = at(e);
    const [fx, fy] = erasedFrom ?? [x, y];
    erasedFrom = [x, y];
    const r = reach();
    const steps = Math.max(1, Math.ceil(Math.hypot(x - fx, y - fy) / (r / 2)));
    // Only the points go through the steps; each cut stroke is drawn again once, after.
    let work = strokes.map((s) => ({ s, pts: s.points, cut: false }));
    for (let i = 1; i <= steps; i++) {
      const cx = fx + ((x - fx) * i) / steps;
      const cy = fy + ((y - fy) * i) / steps;
      work = work.flatMap((w) => {
        if (!w.pts) return [w];
        const pieces = cut(w.pts, cx, cy, r, w.s.tip === 'brush' ? w.s.width * 2.4 : w.s.width);
        return pieces ? pieces.map((p) => ({ s: w.s, pts: p, cut: true })) : [w];
      });
    }
    // A stroke with no points of its own is lifted whole.
    const next = work.map((w) => (w.cut ? piece(w.s, w.pts!) : w.s)).filter((s) => s.points || !touched(s));
    if (next.length !== strokes.length || next.some((s, i) => s !== strokes[i])) strokes = next;
    draw();
  }

  function down(e: PointerEvent) {
    canvas.setPointerCapture(e.pointerId);
    undo.push(strokes);
    erasedFrom = null;
    if (erasing) return eraseAt(e);
    points = [point(e)];
    draw();
  }
  /** A point of the stroke. Only a pen's pressure counts; a mouse reports a fixed one. */
  function point(e: PointerEvent): Point {
    const [x, y] = at(e);
    return { x, y, pressure: e.pointerType === 'pen' ? e.pressure : 0 };
  }
  function move(e: PointerEvent) {
    if (erasing) ring = at(e);
    if (!(e.buttons & 1)) return erasing && !whole ? draw() : undefined;
    if (erasing) return eraseAt(e);
    if (!points) return;
    const all = e.getCoalescedEvents?.() ?? [e];
    for (const c of all.length ? all : [e]) points.push(point(c as PointerEvent));
    draw();
  }
  function up() {
    const done = current(true);
    if (done) {
      strokes = [...strokes, done];
      points = null;
    }
    // A press that changed nothing leaves nothing to undo.
    if (undo.length && undo[undo.length - 1] === strokes) undo.pop();
    draw();
  }

  function back() {
    const prev = undo.pop();
    if (prev) {
      strokes = prev;
      draw();
    }
  }

  function svg(): string {
    const esc = (s: string) => s.replace(/[<>&"]/g, '');
    const paths = strokes.map((s) => {
      // A brush outline cannot give back its points, so it keeps them for the eraser's tip.
      const kept = s.points ? ` data-points="${writePoints(s.points)}"` : '';
      if (s.tip === 'brush') return `  <path d="${esc(s.d)}" fill="${esc(s.color)}" stroke="none" data-tip="brush" data-size="${s.width}"${kept}/>`;
      const look = TIPS[s.tip];
      const alpha = look.opacity < 1 ? ` stroke-opacity="${look.opacity}"` : '';
      return `  <path d="${esc(s.d)}" fill="none" stroke="${esc(s.color)}" stroke-width="${s.width}"${alpha} stroke-linecap="${look.cap}" stroke-linejoin="round" data-tip="${s.tip}"/>`;
    });
    const back = ground ? `  <rect width="${sheet.w}" height="${sheet.h}" fill="${esc(ground)}" data-mandala="ground"/>\n` : '';
    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${sheet.w} ${sheet.h}" width="${sheet.w}" height="${sheet.h}" data-mandala="drawing">\n${back}${paths.join('\n')}\n</svg>\n`;
  }

  async function done() {
    if (saving) return;
    if (!name && !strokes.length) return onCancel();
    saving = true;
    const bytes = new TextEncoder().encode(svg());
    const saved = name ? await savePicture(name, bytes, true) : await savePicture(stampedName('Drawing', 'svg'), bytes);
    onDone(saved, !name);
  }

  function key(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.stopPropagation();
      onCancel();
    } else if (modHeld(e) && e.key === 'z') {
      e.preventDefault();
      back();
    } else if (modHeld(e) && e.key === 'Enter') {
      e.preventDefault();
      done();
    }
  }

  async function load(n: string) {
    const bytes = await readPicture(n).catch(() => null);
    if (!bytes) return;
    const doc = new DOMParser().parseFromString(new TextDecoder().decode(bytes), 'image/svg+xml');
    const root = doc.documentElement;
    const box = root.getAttribute('viewBox')?.split(/[\s,]+/).map(Number);
    if (box && box.length === 4 && box[2] > 0 && box[3] > 0) sheet = { w: box[2], h: box[3] };
    ground = doc.querySelector('rect[data-mandala="ground"]')?.getAttribute('fill') ?? null;
    // A path's tip is in `data-tip`; a filled path from elsewhere is read as a brush, any other as a pen.
    const tipOf = (p: Element): Tip => {
      const t = p.getAttribute('data-tip');
      if (t === 'brush' || t === 'marker' || t === 'pencil' || t === 'pen') return t;
      const fill = p.getAttribute('fill');
      return fill && fill !== 'none' ? 'brush' : 'pen';
    };
    strokes = [...doc.querySelectorAll('path')].map((p) => {
      const t = tipOf(p);
      const d = p.getAttribute('d') ?? '';
      return {
        d,
        points: t === 'brush' ? readPoints(p.getAttribute('data-points')) : pointsOfLine(d),
        color: (t === 'brush' ? p.getAttribute('fill') : p.getAttribute('stroke')) ?? INKS[0].color,
        width: Number(p.getAttribute(t === 'brush' ? 'data-size' : 'stroke-width')) || PEN,
        tip: t,
      };
    }).filter((s) => s.d);
    measure();
  }

  onMount(() => {
    measure();
    if (name) load(name);
    observer = new ResizeObserver(() => measure());
    observer.observe(host.parentElement ?? host);
    if (tools) observer.observe(tools);
  });
  onDestroy(() => observer?.disconnect());
</script>

<svelte:window onkeydown={key} />

<div class="draw" bind:this={host} style="left: {rect.left}px; top: {rect.top}px; width: {rect.width}px; height: {rect.height}px" transition:fade={{ duration: 260 }}>
  <canvas
    bind:this={canvas}
    class:erasing
    class:tip={erasing && !whole}
    style="width: {sheet.w * scale}px; height: {sheet.h * scale}px; background: {ground ?? BARE}"
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={up}
    onpointerleave={() => ((ring = null), draw())}
    aria-label="Drawing sheet"
  ></canvas>
  <div class="tools" role="toolbar" aria-label="Drawing" bind:this={tools}>
    {#each TIP_NAMES as t}
      <button class="tool" class:on={!erasing && tip === t.tip} aria-label={t.label} aria-pressed={!erasing && tip === t.tip} title={t.label} onclick={() => ((tip = t.tip), (erasing = false))}><Icon name={t.tip} /></button>
    {/each}
    <span class="rule" aria-hidden="true"></span>
    {#each INKS as i}
      <button class="ink" class:on={!erasing && ink === i.color} style="--ink: {i.color}" aria-label={i.label} aria-pressed={!erasing && ink === i.color} onclick={() => ((ink = i.color), (erasing = false))}></button>
    {/each}
    <!-- Any other ink, from the system's color picker. -->
    <label class="ink any" class:on={!erasing && !INKS.some((i) => i.color === ink)} style="--ink: {ink}" title="Any color">
      <input type="color" bind:value={ink} oninput={() => (erasing = false)} aria-label="Pen color" />
    </label>
    <span class="rule" aria-hidden="true"></span>
    <label class="size" title="Pen size">
      <span class="dot" style="width: {Math.max(2, size * scale)}px; height: {Math.max(2, size * scale)}px; background: {ink}" aria-hidden="true"></span>
      <input type="range" min="1" max="24" step="0.5" bind:value={size} aria-label="Pen size" />
    </label>
    <span class="rule" aria-hidden="true"></span>
    <label class="ground" class:clear={!ground} style="--ground: {ground ?? 'transparent'}" title="Sheet color">
      <input type="color" value={ground ?? '#ece6da'} oninput={(e) => (ground = e.currentTarget.value)} aria-label="Sheet color" />
    </label>
    {#if ground}
      <button class="tool small" aria-label="Clear sheet color" title="Clear sheet color" onclick={() => (ground = null)} transition:fade={{ duration: 160 }}><Icon name="close" size={14} /></button>
    {/if}
    <button class="tool" class:on={erasing} aria-label="Eraser" aria-pressed={erasing} title="Eraser" onclick={() => (erasing = !erasing)}><Icon name="eraser" /></button>
    {#if erasing}
      <button class="tool small" class:on={whole} aria-label="Whole strokes" aria-pressed={whole} title="Lift whole strokes" onclick={() => (whole = !whole)} transition:fade={{ duration: 160 }}><Icon name="stroke" size={14} /></button>
    {/if}
    <span class="gap"></span>
    {#if name}
      <!-- A saved drawing is let go like a note: held, and it rests for a day. -->
      <button class="pill sand" aria-label="Hold to let go of this drawing" use:hold={{ done: () => onDelete(name!) }}><Icon name="wind" />Let go</button>
    {/if}
    <button class="pill" onclick={onCancel}><Icon name="close" />Cancel</button>
    <button class="pill stone" disabled={saving} onclick={done}><Icon name="check" />Done</button>
  </div>
</div>

<style>
  .draw {
    position: fixed;
    z-index: 6;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 18px;
    background: rgb(14 13 16 / 0.86);
    backdrop-filter: blur(6px);
  }
  canvas {
    display: block;
    background: var(--raised);
    border: 1px solid var(--line);
    border-radius: 14px;
    box-shadow: 0 18px 48px rgb(0 0 0 / 0.45);
    cursor: crosshair;
    touch-action: none;
  }
  /* The eraser tip draws its own circle. */
  canvas.erasing.tip {
    cursor: none;
  }
  canvas.erasing {
    cursor: cell;
  }
  /* In a narrow page the tools wrap onto a second line, never past the page's edges. */
  .tools {
    max-width: calc(100% - 32px);
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    align-items: center;
    gap: 10px;
  }
  .ink {
    width: 18px;
    height: 18px;
    padding: 0;
    border-radius: 50%;
    border: 2px solid transparent;
    background: var(--ink);
    background-clip: content-box;
    outline: 1px solid transparent;
    outline-offset: 2px;
    transition: outline-color var(--quick) var(--ease), transform var(--quick) var(--ease);
  }
  .ink:hover {
    transform: scale(1.1);
  }
  .ink.on {
    outline-color: var(--ink);
  }
  .tool {
    width: 28px;
    height: 28px;
    padding: 0;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--ash);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    transition: background var(--quick) var(--ease), color var(--quick) var(--ease);
  }
  .tool:hover,
  .tool.on {
    background: var(--hover);
    color: var(--bone);
  }
  .gap {
    width: 18px;
  }
  .rule {
    width: 1px;
    height: 18px;
    background: var(--line);
  }
  /* A color input, drawn as a swatch: the picker opens on a click. */
  .any,
  .ground {
    position: relative;
    cursor: pointer;
  }
  .any input,
  .ground input {
    position: absolute;
    inset: 0;
    /* A color input keeps its own size (about 50 by 27): held to its swatch, it covers no tool beside it. */
    width: 100%;
    height: 100%;
    padding: 0;
    border: 0;
    opacity: 0;
    cursor: pointer;
  }
  .any {
    background: conic-gradient(#d9653f, #d9ae6c, #5aae88, #5b82cf, #a9bcc6, #d9653f);
    background-clip: content-box;
  }
  .any.on {
    outline-color: var(--ink);
  }
  .ground {
    width: 22px;
    height: 16px;
    border-radius: 4px;
    border: 1px solid var(--line-strong);
    background: var(--ground);
  }
  /* No sheet color: a diagonal line through an empty swatch. */
  .ground.clear {
    background: linear-gradient(to top right, transparent calc(50% - 0.7px), var(--dust) 50%, transparent calc(50% + 0.7px));
  }
  .size {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .dot {
    flex: none;
    border-radius: 50%;
    transition: width var(--quick) var(--ease), height var(--quick) var(--ease);
  }
  .size input {
    -webkit-appearance: none;
    appearance: none;
    width: 84px;
    height: 16px;
    background: transparent;
    margin: 0;
  }
  .size input::-webkit-slider-runnable-track {
    height: 2px;
    border-radius: 2px;
    background: var(--line-strong);
  }
  .size input::-webkit-slider-thumb {
    -webkit-appearance: none;
    width: 12px;
    height: 12px;
    margin-top: -5px;
    border-radius: 50%;
    background: var(--bone);
  }
  .tool.small {
    width: 20px;
    height: 20px;
    margin-left: -6px;
  }
  .pill {
    height: 30px;
  }
</style>
