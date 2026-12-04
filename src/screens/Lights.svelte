<script lang="ts">
  import { onMount } from "svelte";
  import { t, tOr } from "../i18n";
  import type { Backend } from "../lib/backend";
  import type { Key } from "../lib/bindings/Key";
  import type { Keyboard } from "../lib/bindings/Keyboard";
  import type { Lights } from "../lib/bindings/Lights";
  import { LatestSender } from "../lib/sender";
  import Colors from "./Colors.svelte";

  interface Props {
    keyboard: Keyboard;
    layout: Key[];
    backend: Backend;
    attempt: (action: Promise<void>) => Promise<void>;
    onfail: (error: unknown) => void;
  }
  let { keyboard, layout, backend, attempt, onfail }: Props = $props();

  const SOLID = 3;
  const PER_KEY = 4;
  // solid, breathing, wave, reaction to key press
  const COLORED = [SOLID, 5, 6, 7];

  // what the user is choosing; the keyboard's own values show again when nothing is left to send
  let editing = $state<Lights | null>(null);
  let signalrgb = $state(false); // protocol 1 can only be guessed at
  let tab = $state(0);
  const tabs = [t("lights.tab.effects"), t("lights.tab.colors")];
  const lights = $derived(editing ?? keyboard.lights);
  const moves = $derived(lights.effect !== SOLID && lights.effect !== PER_KEY);

  const sender = new LatestSender<Lights>(
    (value) => backend.setLights(value),
    (error) => onfail(error),
    () => (editing = null),
  );

  function change(part: Partial<Lights>) {
    editing = { ...lights, ...part };
    sender.push(editing);
  }

  onMount(() => {
    const look = async () => {
      if (!keyboard.status) signalrgb = await backend.signalrgbOpen();
    };
    void backend.watchLights(true);
    void look();
    const timer = setInterval(look, 5000);
    return () => {
      clearInterval(timer);
      void backend.watchLights(false);
    };
  });
</script>

<div class="page" class:large={tab === 1}>
  <div class="segmented" role="tablist" style:--count={tabs.length} style:--index={tab}>
    {#each tabs as name, n}
      <button role="tab" aria-selected={tab === n} onclick={() => (tab = n)}>{name}</button>
    {/each}
  </div>

  {#if keyboard.status?.pc_colors}
    <p class="notice">{t("lights.pc_colors")}</p>
  {:else if signalrgb && !keyboard.status}
    <p class="notice">{t("lights.signalrgb")}</p>
  {/if}

  {#if tab === 1}
    <Colors {keyboard} {layout} {backend} {attempt} {onfail} />
  {:else}
    <section>
      <h2>{t("lights.effect")}</h2>
      <div class="effects" role="radiogroup" aria-label={t("lights.effect")}>
        {#each Array(keyboard.effects) as _, n}
          <button role="radio" aria-checked={lights.effect === n} onclick={() => change({ effect: n })}>
            <span class="preview p{n}" style:--color={lights.color}></span>
            <span>{tOr(`effect.${n}`, t("effect.other", { n }))}</span>
          </button>
        {/each}
      </div>
    </section>

    <section>
      <h2>{t("lights.general")}</h2>
      <div class="card rows">
        <label>
          <span>{t("lights.power")}</span>
          <input
            class="switch"
            type="checkbox"
            role="switch"
            checked={lights.on}
            onchange={(e) => change({ on: e.currentTarget.checked })}
          />
        </label>
        <label>
          <span>{t("lights.brightness")}</span>
          <span class="control">
            <input
              type="range"
              min="31"
              max="255"
              value={lights.brightness}
              style:--fill="{((lights.brightness - 31) / 224) * 100}%"
              oninput={(e) => change({ brightness: e.currentTarget.valueAsNumber })}
            />
            <output>{Math.round((lights.brightness / 255) * 100)}%</output>
          </span>
        </label>
        <!-- only the settings the chosen effect uses -->
        {#if moves}
          <label>
            <span>{t("lights.speed")}</span>
            <span class="control">
              <input
                type="range"
                min="1"
                max="16"
                value={lights.speed}
                style:--fill="{((lights.speed - 1) / 15) * 100}%"
                oninput={(e) => change({ speed: e.currentTarget.valueAsNumber })}
              />
              <output>{lights.speed}</output>
            </span>
          </label>
        {/if}
        {#if COLORED.includes(lights.effect)}
          <label>
            <span>{t("lights.color")}</span>
            <span class="control">
              <output class="muted">{lights.color}</output>
              <input
                type="color"
                value={lights.color.toLowerCase()}
                oninput={(e) => change({ color: e.currentTarget.value.toUpperCase() })}
              />
            </span>
          </label>
        {/if}
      </div>
    </section>

    {#if !keyboard.status}<p class="muted">{t("lights.fn")}</p>{/if}
  {/if}
</div>

<style>
  .segmented {
    align-self: center;
  }
  .large {
    max-width: 1200px;
  }
  .effects {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(116px, 1fr));
    gap: 10px;
  }
  .effects button {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 8px;
    border-radius: 12px;
    background: var(--card);
    color: var(--muted);
  }
  .effects button:hover {
    background: var(--hover);
  }
  .effects [aria-checked="true"] {
    border-color: var(--text);
    color: var(--text);
  }
  .preview {
    height: 52px;
    width: 100%;
    border-radius: 7px;
    background: var(--selected);
    opacity: 0.75;
    transition:
      opacity var(--soft),
      background-color 250ms ease;
  }
  [aria-checked="true"] .preview,
  button:hover .preview {
    opacity: 1;
  }
  .p0 {
    background: radial-gradient(circle, #e5484d, #e3a63b, #46a758, #3e8ef7, #8e4ec6);
  }
  .p1 {
    background: linear-gradient(90deg, #e5484d, #e3a63b, #46a758, #3e8ef7, #8e4ec6);
  }
  .p2 {
    background: linear-gradient(#e5484d, #e3a63b, #46a758, #3e8ef7, #8e4ec6);
  }
  .p3 {
    background: var(--color);
  }
  .p4 {
    background: conic-gradient(#e5484d 25%, #3e8ef7 0 50%, #e3a63b 0 75%, #46a758 0) 0 0 / 26px 26px;
  }
  .p5 {
    background: radial-gradient(circle, var(--color), color-mix(in srgb, var(--color) 20%, black));
  }
  .p6 {
    background: repeating-linear-gradient(90deg, var(--color) 0, color-mix(in srgb, var(--color) 15%, black) 30px, var(--color) 60px);
  }
  .p7 {
    background: radial-gradient(circle at 35% 55%, var(--color) 14%, #222 40%);
  }
  .control {
    display: flex;
    align-items: center;
    gap: 14px;
  }
  .control input[type="range"] {
    width: 240px;
  }
  .control output {
    min-width: 44px;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
</style>
