<script lang="ts">
  import { t } from "../i18n";
  import type { Key } from "./bindings/Key";
  import { codeCap, codeName } from "./keycodes";

  interface Props {
    layout: Key[];
    codes: Record<string, number>;
    colors: Record<string, string>;
    /** Keys marked as changed. */
    changed?: Set<string>;
    /** Keys that the keyboard has locked, such as Windows. */
    locked?: Set<string>;
    /** Keys that are switched on, such as Caps Lock. */
    on?: Set<string>;
    /** Shows the colors larger. */
    lit?: boolean;
    selected: string | null;
    onselect: (id: string) => void;
    /** Every key that the mouse crosses while its button is held. */
    ondrag?: (id: string) => void;
  }
  let { layout, codes, colors, changed = new Set(), locked = new Set(), on = new Set(), lit = false, selected, onselect, ondrag }: Props = $props();

  const UNIT = 56;
  const GAP = 4;
  const width = $derived(Math.max(0, ...layout.map((k) => k.x + k.w)) * UNIT);
  const height = $derived(Math.max(0, ...layout.map((k) => k.y + k.h)) * UNIT);

  const box = (k: Key) => ({ x: k.x * UNIT + GAP / 2, y: k.y * UNIT + GAP / 2, w: k.w * UNIT - GAP, h: k.h * UNIT - GAP });

  // Enter is narrower on its lower row
  function enterPath(k: Key): string {
    const { x, y, w, h } = box(k);
    const r = 7;
    const step = 0.25 * UNIT;
    const middle = y + UNIT - GAP;
    return (
      `M${x + r},${y} H${x + w - r} Q${x + w},${y} ${x + w},${y + r} V${y + h - r} Q${x + w},${y + h} ${x + w - r},${y + h}` +
      ` H${x + step + r} Q${x + step},${y + h} ${x + step},${y + h - r} V${middle} H${x + r} Q${x},${middle} ${x},${middle - r}` +
      ` V${y + r} Q${x},${y} ${x + r},${y} Z`
    );
  }

  const name = (k: Key) => k.label || t("code.space");

  // leaving counts too: it is how a drag leaves the first key
  function cross(event: MouseEvent, id: string) {
    if (event.buttons === 1) ondrag?.(id);
  }

  function press(event: KeyboardEvent, id: string) {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      onselect(id);
    }
  }
</script>

<svg viewBox="0 0 {width} {height}" role="group" aria-label={t("app.name")}>
  {#each layout as key (key.id)}
    {@const b = box(key)}
    {@const cap = codeCap(codes[key.id])}
    <g
      role="button"
      tabindex="0"
      data-key={key.id}
      aria-label="{name(key)}: {codeName(codes[key.id])}{locked.has(key.id) ? `, ${t('keys.locked.win')}` : ''}{on.has(key.id) ? `, ${t('keys.on')}` : ''}"
      aria-pressed={selected === key.id}
      onclick={() => onselect(key.id)}
      onkeydown={(e) => press(e, key.id)}
      onmouseenter={(e) => cross(e, key.id)}
      onmouseleave={(e) => cross(e, key.id)}
    >
      {#if key.id === "enter"}
        <path class="cap" d={enterPath(key)} />
      {:else}
        <rect class="cap" x={b.x} y={b.y} width={b.w} height={b.h} rx="7" />
      {/if}
      <text
        x={b.x + b.w / 2}
        y={b.y + 27}
        textLength={cap.length * 6.6 > b.w - 8 ? b.w - 8 : undefined}
        lengthAdjust="spacingAndGlyphs">{cap}</text
      >
      {#if changed.has(key.id)}<circle class="changed" cx={b.x + b.w - 9} cy={b.y + 9} r="3" />{/if}
      {#if on.has(key.id)}<circle class="on" data-on cx={b.x + 9} cy={b.y + 9} r="3" />{/if}
      {#if locked.has(key.id)}
        <g class="lock" data-locked transform="translate({b.x + 5} {b.y + 4})">
          <path d="M2.5 5.5V4a2.5 2.5 0 0 1 5 0v1.5" />
          <rect x="1" y="5.5" width="8" height="6" rx="1.5" />
        </g>
      {/if}
      {#if lit}
        <rect class="led lit" x={b.x + b.w / 2 - 18} y={b.y + b.h - 18} width="36" height="11" rx="4" fill={colors[key.id]} />
      {:else}
        <rect class="led" x={b.x + b.w / 2 - 12} y={b.y + b.h - 11} width="24" height="4" rx="2" fill={colors[key.id]} />
      {/if}
    </g>
  {/each}
</svg>

<style>
  svg {
    display: block;
    width: 100%;
    max-width: 1200px;
    max-height: max(260px, calc(100vh - 360px));
    margin: 0 auto;
    user-select: none;
  }
  g {
    cursor: pointer;
    outline: none;
  }
  .cap {
    fill: var(--cap);
    stroke: var(--line);
    stroke-width: 1.5;
    transition:
      fill var(--soft),
      stroke var(--soft);
  }
  g:hover .cap {
    fill: var(--hover);
  }
  g:focus-visible .cap {
    stroke: var(--focus);
  }
  g[aria-pressed="true"] .cap {
    fill: var(--selected);
    stroke: var(--text);
  }
  g {
    transform-box: fill-box;
    transform-origin: center;
    transition: transform var(--soft);
  }
  g:active {
    transform: scale(0.95);
  }
  text {
    fill: var(--text);
    font-size: 12.5px;
    text-anchor: middle;
    pointer-events: none;
  }
  .changed {
    fill: var(--warn);
    pointer-events: none;
    animation: appear 200ms ease;
  }
  @keyframes appear {
    from {
      opacity: 0;
    }
  }
  .on {
    fill: var(--ok);
    pointer-events: none;
    animation: appear 200ms ease;
  }
  .lock {
    pointer-events: none;
    animation: appear 200ms ease;
  }
  .lock path {
    fill: none;
    stroke: var(--warn);
    stroke-width: 1.4;
  }
  .lock rect {
    fill: var(--warn);
  }
  .led {
    pointer-events: none;
    transition: fill 250ms ease;
  }
  .lit {
    stroke: var(--selected);
  }
</style>
