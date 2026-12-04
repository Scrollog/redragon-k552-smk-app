<script lang="ts">
  import { t, type TextKey } from "../i18n";
  import type { Backend } from "../lib/backend";
  import type { Key } from "../lib/bindings/Key";
  import type { Keyboard } from "../lib/bindings/Keyboard";
  import { allKeys, keyGroups } from "../lib/keyGroups";
  import KeyboardView from "../lib/KeyboardView.svelte";
  import { LatestSender } from "../lib/sender";

  interface Props {
    keyboard: Keyboard;
    layout: Key[];
    backend: Backend;
    attempt: (action: Promise<void>) => Promise<void>;
    onfail: (error: unknown) => void;
  }
  let { keyboard, layout, backend, attempt, onfail }: Props = $props();

  const PER_KEY = 4;
  const palette = [
    "#FFFFFF",
    "#FF0000",
    "#FF4000",
    "#FFA000",
    "#FFFF00",
    "#00FF00",
    "#00FFC0",
    "#00FFFF",
    "#0000FF",
    "#8000FF",
    "#FF00FF",
    "#000000",
  ];

  let color = $state(palette[1]);
  let picking = $state(false);
  // painted keys that may still be on the way to the keyboard
  let painted = $state<Record<string, string> | null>(null);
  const colors = $derived({ ...keyboard.colors, ...painted } as Record<string, string>);
  const codes = $derived(keyboard.layers[0] as Record<string, number>);

  const sender = new LatestSender<Record<string, string>>(
    (value) => backend.setColors(value),
    (error) => onfail(error),
    () => (painted = null),
  );

  function paint(keys: string[]) {
    const different = keys.filter((id) => colors[id] !== color);
    if (different.length === 0 && keyboard.lights.effect === PER_KEY) return;
    painted = { ...painted, ...Object.fromEntries(keys.map((id) => [id, color])) };
    sender.push({ ...painted });
  }

  function select(id: string) {
    if (picking) {
      color = colors[id];
      picking = false;
    } else {
      paint([id]);
    }
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && (picking = false)} />

<div class="screen">
  {#if !keyboard.lights.on}
    <div class="notice">
      <span>{t("colors.off")}</span>
      <button onclick={() => attempt(backend.setLights({ ...keyboard.lights, on: true }))}>{t("colors.off.fix")}</button>
    </div>
  {:else if keyboard.lights.effect !== PER_KEY}
    <div class="notice">
      <span>{t("colors.effect")}</span>
      <button onclick={() => attempt(backend.setLights({ ...keyboard.lights, effect: PER_KEY }))}>{t("colors.effect.fix")}</button>
    </div>
  {/if}

  <KeyboardView {layout} {codes} {colors} lit selected={null} onselect={select} ondrag={picking ? undefined : (id) => paint([id])} />

  <section class="card tools">
    <div class="part">
      <h2>{t("colors.color")}</h2>
      <div class="line">
        {#each palette as c (c)}
          <button class="dot" aria-label={c} aria-pressed={color === c} style:--color={c} onclick={() => (color = c)}></button>
        {/each}
        <input type="color" aria-label={t("colors.other")} value={color.toLowerCase()} oninput={(e) => (color = e.currentTarget.value.toUpperCase())} />
        <output class="muted" data-testid="color">{color}</output>
        <button class:primary={picking} onclick={() => (picking = !picking)}>{t("colors.pick")}</button>
      </div>
      <p class="muted">{picking ? t("colors.pick.hint") : t("colors.hint")}</p>
    </div>
    <div class="part">
      <h2>{t("colors.groups")}</h2>
      <div class="line">
        <button onclick={() => paint(allKeys(layout))}>{t("colors.all")}</button>
        {#each keyGroups as g (g.id)}
          <button onclick={() => paint(g.keys)}>{t(`colors.group.${g.id}` as TextKey)}</button>
        {/each}
      </div>
    </div>
  </section>
</div>

<style>
  .screen {
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  .notice span {
    flex: 1;
  }
  .tools {
    display: grid;
    grid-template-columns: 1fr 1fr;
  }
  .part {
    padding: 16px 20px;
  }
  .part + .part {
    border-left: 1px solid var(--line);
  }
  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .part p {
    margin-top: 12px;
  }
  .dot {
    width: 26px;
    height: 26px;
    padding: 0;
    border-radius: 50%;
    background: var(--color);
  }
  .dot:hover {
    background: var(--color);
    transform: scale(1.12);
  }
  .dot[aria-pressed="true"] {
    outline: 2px solid var(--text);
    outline-offset: 2px;
  }
</style>
