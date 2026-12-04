<script lang="ts">
  import { onMount } from "svelte";
  import { t, tOr } from "../i18n";
  import { effectColors, MOVING } from "../lib/effects";
  import type { Backend, ToggleKeys } from "../lib/backend";
  import type { Key } from "../lib/bindings/Key";
  import type { Keyboard } from "../lib/bindings/Keyboard";
  import KeyPicker from "../lib/KeyPicker.svelte";
  import KeyboardView from "../lib/KeyboardView.svelte";
  import { actionGroups, codeName, FN, fnLayer, isFn, layerName, TRANSPARENT } from "../lib/keycodes";

  interface Props {
    keyboard: Keyboard;
    layout: Key[];
    factory: Record<string, number>[];
    backend: Backend;
    attempt: (action: Promise<void>) => Promise<void>;
    /** Group of actions to open first. */
    start?: string;
    /** Opens the Lights screen. */
    onlights?: () => void;
  }
  let { keyboard, layout, factory, backend, attempt, start, onlights }: Props = $props();

  let layer = $state(0);
  let selected = $state<string | null>(null);
  let swapping = $state(false);
  // svelte-ignore state_referenced_locally
  let group = $state(start ?? actionGroups[0].id);

  // a keyboard with fewer layers may be connected later
  const shown = $derived(Math.min(layer, keyboard.layers.length - 1));
  const codes = $derived(keyboard.layers[shown] as Record<string, number>);
  const normal = $derived(keyboard.layers[0] as Record<string, number>);
  // the drawing shows the effect that is running, and moves as it does
  let phase = $state(64);
  const lights = $derived(keyboard.lights);
  const moving = $derived(lights.on && MOVING.includes(lights.effect));
  const colors = $derived(effectColors(layout, lights, keyboard.colors as Record<string, string>, Math.round(phase)));
  const effectName = $derived(tOr(`effect.${lights.effect}`, t("effect.other", { n: lights.effect })));

  // Windows keeps the Caps Lock and Scroll Lock state; protocol 2 says whether the Windows key is locked
  let toggles = $state<ToggleKeys>({ caps: false, scroll: false });
  const WIN = [0xe3, 0xe7];
  const CAPS = 0x39;
  const SCROLL = 0x47;
  const winLocked = $derived(new Set(keyboard.status?.win_locked ? layout.filter((k) => WIN.includes(normal[k.id])).map((k) => k.id) : []));
  const onCodes = $derived([...(toggles.caps ? [CAPS] : []), ...(toggles.scroll ? [SCROLL] : [])]);
  const on = $derived(new Set(layout.filter((k) => onCodes.includes(normal[k.id])).map((k) => k.id)));

  onMount(() => {
    const look = async () => (toggles = await backend.toggleKeys().catch(() => ({ caps: false, scroll: false })));
    void look();
    void backend.watchLights(true);
    const timer = setInterval(look, 1000);
    return () => {
      clearInterval(timer);
      void backend.watchLights(false);
    };
  });

  onMount(() => {
    if (window.matchMedia?.("(prefers-reduced-motion: reduce)").matches) return;
    const timer = setInterval(() => {
      if (moving) phase = (phase + lights.speed * 0.6) % 256;
    }, 60);
    return () => clearInterval(timer);
  });
  const key = $derived(layout.find((k) => k.id === selected));
  const original = $derived(key ? factory[shown]?.[key.id] : undefined);
  const changed = $derived(new Set(layout.filter((k) => codes[k.id] !== factory[shown]?.[k.id]).map((k) => k.id)));
  // the firmware ignores the other layers where the normal one has an Fn key
  const locked = $derived(key !== undefined && shown > 0 && isFn(normal[key.id]));

  const fits = (code: number) => {
    if (code === TRANSPARENT) return shown > 0;
    return !isFn(code) || (shown === 0 && fnLayer(code) < keyboard.layers.length);
  };
  // without its Fn key, a layer cannot be reached
  const unreachable = $derived(shown > 0 && !Object.values(normal).some((code) => isFn(code) && fnLayer(code) === shown));
  const groups = $derived(actionGroups.map((g) => ({ ...g, codes: g.codes.filter(fits) })));

  const name = (k: Key) => k.label || t("code.space");

  function select(id: string) {
    if (!swapping || !selected) {
      selected = id;
      return;
    }
    const first = selected;
    swapping = false;
    if (first !== id) void attempt(backend.swapKeys(shown, first, id));
  }

  function openLayer(n: number) {
    layer = n;
    swapping = false;
  }

  function assign(code: number) {
    if (key && code !== codes[key.id]) void attempt(backend.setKey(shown, key.id, code));
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && (swapping = false)} />

<div class="screen">
  <div class="segmented" role="tablist" style:--count={keyboard.layers.length} style:--index={shown}>
    {#each keyboard.layers as _, n}
      <button role="tab" aria-selected={shown === n} onclick={() => openLayer(n)}>{layerName(n)}</button>
    {/each}
  </div>

  {#if unreachable}
    <p class="notice">{t("keys.unreachable", { fn: codeName(FN + shown - 1) })}</p>
  {/if}

  <p class="effect muted" data-testid="effect">
    {lights.on ? t("keys.effect", { name: effectName }) : t("keys.effect.off")}
    {#if keyboard.status?.pc_colors}· {t("keys.effect.pc")}{/if}
    {#if onlights}<button class="link" onclick={onlights}>{t("keys.effect.change")}</button>{/if}
  </p>

  <KeyboardView {layout} {codes} {colors} {changed} locked={winLocked} {on} {selected} onselect={select} />

  {#if !key}
    <p class="muted hint">{t("keys.hint")}</p>
  {:else}
    <section class="card editor">
      {#key selected}
        <div class="info enter">
          <h2>{t("keys.selected", { name: name(key) })}</h2>
          <dl>
            <dt>{t("keys.action")}</dt>
            <dd data-testid="action">{codeName(codes[key.id])}</dd>
            {#if original !== undefined && original !== codes[key.id]}
              <dt>{t("keys.factory")}</dt>
              <dd>{codeName(original)}</dd>
            {/if}
          </dl>
          {#if !locked}
            <button class:primary={swapping} onclick={() => (swapping = !swapping)}>
              {swapping ? t("keys.cancel") : t("keys.swap")}
            </button>
            {#if original !== undefined && original !== codes[key.id]}
              <button onclick={() => assign(original)}>{t("keys.reset")}</button>
            {/if}
          {/if}
        </div>
      {/key}

      <div class="picker">
        {#if locked}
          <p class="muted">{t("keys.locked")}</p>
        {:else if swapping}
          <p class="notice">{t("keys.swap.hint", { name: name(key) })}</p>
        {:else}
          <KeyPicker {groups} bind:group current={codes[key.id]} onpick={assign} />
        {/if}
      </div>
    </section>
  {/if}
</div>

<style>
  .screen {
    display: flex;
    flex-direction: column;
    gap: 20px;
    max-width: 1200px;
    margin: 0 auto;
  }
  .segmented {
    align-self: center;
  }
  .hint {
    text-align: center;
  }
  .effect {
    margin: -8px 0 -12px;
    text-align: center;
    font-size: 13px;
  }
  .link {
    padding: 0 4px;
    border: none;
    background: none;
    color: var(--text);
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  .editor {
    display: grid;
    grid-template-columns: 240px 1fr;
    animation: enter 220ms cubic-bezier(0.2, 0, 0, 1);
  }
  .info {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 16px 20px;
    border-right: 1px solid var(--line);
  }
  .info h2 {
    margin: 0;
  }
  .picker {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 16px 20px;
    min-width: 0;
    min-height: 168px;
  }
</style>
