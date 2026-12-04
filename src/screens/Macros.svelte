<script lang="ts">
  import { t, type TextKey } from "../i18n";
  import type { Backend } from "../lib/backend";
  import type { Key } from "../lib/bindings/Key";
  import type { Keyboard } from "../lib/bindings/Keyboard";
  import type { Step } from "../lib/bindings/Step";
  import Icon from "../lib/Icon.svelte";
  import { actionGroups, codeName, layerName, macroCode, macroGroups, mediaGroups } from "../lib/keycodes";
  import KeyPicker from "../lib/KeyPicker.svelte";
  import { LatestSender } from "../lib/sender";

  interface Props {
    keyboard: Keyboard;
    layout: Key[];
    backend: Backend;
    onfail: (error: unknown) => void;
    /** Opens the screen that puts a macro on a key. */
    onplace: () => void;
  }
  let { keyboard, layout, backend, onfail, onplace }: Props = $props();

  type Kind = "tap" | "down" | "up" | "wait" | "media";
  const v2 = $derived(keyboard.protocol >= 2);
  const kinds = $derived<Kind[]>(v2 ? ["tap", "down", "up", "wait", "media"] : ["tap", "down", "up", "wait"]);
  const repeats = [0, 1, 2] as const;
  const modifiers = [0xe0, 0xe1, 0xe2, 0xe3];
  const WAIT_MAX = 255; // x 10 ms

  let selected = $state(0);
  let kind = $state<Kind>("tap");
  let group = $state(actionGroups[0].id);
  let mediaGroup = $state(mediaGroups[0].id);
  let held = $state<number[]>([]);
  let wait = $state(100);
  // what the user is building; the keyboard's own macros show again when nothing is left to send
  let editing = $state<Step[][] | null>(null);

  const macros = $derived(editing ?? keyboard.macros ?? []);
  // how it repeats is the first step in the keyboard, and a choice of its own on the screen
  const repeat = $derived(macros[selected]?.[0]?.do === "repeat" ? macros[selected][0].value : 0);
  const steps = $derived(body(macros[selected] ?? []));
  const total = $derived(Math.floor((keyboard.macro_bytes - macros.length) / 2));
  const used = $derived(macros.reduce((sum, m) => sum + m.length, 0));

  const sender = new LatestSender<Step[][]>(
    (value) => backend.setMacros(value),
    (error) => onfail(error),
    () => (editing = null),
  );

  const places = $derived(
    keyboard.layers.flatMap((layer, n) =>
      layout
        .filter((k) => (layer as Record<string, number>)[k.id] === macroCode(selected))
        .map((k) => `${k.label || t("code.space")} (${layerName(n)})`),
    ),
  );

  function body(list: Step[]) {
    return list[0]?.do === "repeat" ? list.slice(1) : list;
  }

  function change(next: Step[], mode = repeat) {
    const full: Step[] = mode ? [{ do: "repeat", value: mode }, ...next] : next;
    const list = macros.map((m, i) => (i === selected ? full : m));
    editing = list;
    sender.push(list);
  }

  const add = (...more: Step[]) => {
    if (used + more.length <= total) change([...steps, ...more]);
  };

  function pick(code: number) {
    if (kind === "wait") return;
    if (kind === "media") return add({ do: "media", value: code });
    if (kind !== "tap") return add({ do: kind, value: code });
    const chosen = held.filter((m) => m !== code);
    add(
      ...chosen.map((value): Step => ({ do: "down", value })),
      { do: "tap", value: code },
      ...[...chosen].reverse().map((value): Step => ({ do: "up", value })),
    );
  }

  const toUnits = (ms: number) => Math.min(WAIT_MAX, Math.max(1, Math.round((ms || 0) / 10)));

  const remove = (at: number) => change(steps.filter((_, i) => i !== at));
  const replace = (at: number, step: Step) => change(steps.map((s, i) => (i === at ? step : s)));

  function move(at: number, by: number) {
    const next = [...steps];
    [next[at], next[at + by]] = [next[at + by], next[at]];
    change(next);
  }

  const describe = (s: Step) => (s.do === "wait" ? t("macro.ms", { n: s.value * 10 }) : codeName(s.value));
  const summary = (list: Step[]) =>
    body(list).length === 0
      ? t("macro.empty")
      : body(list)
          .filter((s) => s.do === "tap" || s.do === "down" || s.do === "media")
          .map(describe)
          .join(" ") || t("macro.other");
  const leftHeld = $derived(
    steps.some((s, i) => s.do === "down" && !steps.slice(i + 1).some((later) => later.do === "up" && later.value === s.value)),
  );
</script>

{#if keyboard.macros === null && !editing}
  <div class="notice">
    <span>{t("macro.unreadable")}</span>
    <button onclick={() => backend.setMacros([]).catch(onfail)}>{t("macro.start_again")}</button>
  </div>
{:else}
  <div class="screen">
    <div class="side">
      <ul class="card list" aria-label={t("nav.macros")}>
        {#each macros as m, n}
          <li>
            <button class="item" aria-pressed={selected === n} onclick={() => (selected = n)}>
              <span>{t("code.macro", { n: n + 1 })}</span>
              <small class="muted">{summary(m)}</small>
            </button>
          </li>
        {/each}
      </ul>
      <div class="space">
        <span class="muted">{t("macro.space", { used, total })}</span>
        <div class="bar"><div style:width="{Math.min(100, (used / total) * 100)}%"></div></div>
        <!-- always there, so that nothing moves -->
        <p class="sending muted" class:on={editing !== null} role="status">{editing ? t("macro.sending") : ""}</p>
      </div>
    </div>

    {#key selected}
      <div class="editor enter">
        <section class="card">
          <header>
            <div>
              <h2>{t("code.macro", { n: selected + 1 })}</h2>
              <p class="muted" data-testid="places">
                {places.length ? t("macro.places", { keys: places.join(", ") }) : t("macro.no_place")}
              </p>
            </div>
            <button onclick={onplace}>{t("macro.place")}</button>
            <button disabled={steps.length === 0 && !repeat} onclick={() => change([], 0)}>{t("macro.clear")}</button>
          </header>
          {#if v2}
            <div class="repeat">
              <div class="segmented" role="radiogroup" aria-label={t("macro.repeat")} style:--count={repeats.length} style:--index={repeats.indexOf(repeat as 0)}>
                {#each repeats as mode (mode)}
                  <button
                    role="radio"
                    aria-checked={repeat === mode}
                    disabled={repeat === 0 && used >= total}
                    onclick={() => repeat !== mode && change(steps, mode)}>{t(`macro.repeat.${mode}`)}</button
                  >
                {/each}
              </div>
              <p class="muted">{t(`macro.repeat.${repeat === 1 || repeat === 2 ? repeat : 0}.hint`)}</p>
            </div>
          {/if}
          <ol>
            {#each steps as step, at}
              <li>
                <span class="number muted">{at + 1}</span>
                <span class="muted kind">{t(`macro.${step.do}`)}</span>
                {#if step.do === "wait"}
                  <span class="what">
                    <input
                      type="number"
                      min="10"
                      max="2550"
                      step="10"
                      aria-label={t("macro.wait")}
                      value={step.value * 10}
                      onchange={(e) => {
                        const value = toUnits(e.currentTarget.valueAsNumber);
                        e.currentTarget.value = String(value * 10);
                        replace(at, { do: "wait", value });
                      }}
                    /> ms
                  </span>
                {:else}
                  <span class="what"><kbd>{describe(step)}</kbd></span>
                {/if}
                <button class="small" aria-label={t("macro.up.move", { n: at + 1 })} disabled={at === 0} onclick={() => move(at, -1)}>
                  <Icon name="up" />
                </button>
                <button
                  class="small"
                  aria-label={t("macro.down.move", { n: at + 1 })}
                  disabled={at === steps.length - 1}
                  onclick={() => move(at, 1)}
                >
                  <Icon name="down" />
                </button>
                <button class="small" aria-label={t("macro.remove", { n: at + 1 })} onclick={() => remove(at)}>
                  <Icon name="close" />
                </button>
              </li>
            {:else}
              <li class="muted none">{t("macro.none")}</li>
            {/each}
          </ol>
          {#if leftHeld}<p class="muted foot">{t("macro.left_held")}</p>{/if}
        </section>

        <section class="card add">
          <h2>{t("macro.add")}</h2>
          <div class="segmented" role="tablist" style:--count={kinds.length} style:--index={kinds.indexOf(kind)}>
            {#each kinds as k (k)}
              <button role="tab" aria-selected={kind === k} onclick={() => (kind = k)}>{t(`macro.${k}`)}</button>
            {/each}
          </div>
          {#if used >= total}
            <p class="notice">{t("macro.full")}</p>
          {:else if kind === "wait"}
            <div class="line">
              <input type="number" min="10" max="2550" step="10" aria-label={t("macro.time")} bind:value={wait} /> ms
              <button onclick={() => add({ do: "wait", value: toUnits(wait) })}>{t("macro.add.wait")}</button>
            </div>
            <p class="muted">{t("macro.wait.hint")}</p>
          {:else if kind === "media"}
            <KeyPicker groups={mediaGroups} bind:group={mediaGroup} onpick={pick} />
          {:else}
            {#if kind === "tap"}
              <div class="line">
                <span class="muted">{t("macro.with")}</span>
                {#each modifiers as m (m)}
                  <button
                    aria-pressed={held.includes(m)}
                    class:primary={held.includes(m)}
                    aria-label={t("macro.with.key", { key: codeName(m) })}
                    onclick={() => (held = held.includes(m) ? held.filter((h) => h !== m) : [...held, m])}>{codeName(m)}</button
                  >
                {/each}
              </div>
            {/if}
            <KeyPicker groups={macroGroups} bind:group onpick={pick} />
          {/if}
        </section>
      </div>
    {/key}
  </div>
{/if}

<style>
  .screen {
    display: grid;
    grid-template-columns: 240px 1fr;
    gap: 20px;
    max-width: 1200px;
    margin: 0 auto;
  }
  ul,
  ol {
    list-style: none;
    margin: 0;
    padding: 6px;
  }
  .side {
    align-self: start;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    background: none;
    border-color: transparent;
    text-align: left;
    white-space: nowrap;
  }
  .item:hover {
    background: var(--hover);
  }
  .item[aria-pressed="true"] {
    background: var(--selected);
  }
  .item small {
    flex: 1;
    overflow: hidden;
    text-align: right;
    text-overflow: ellipsis;
  }
  .repeat {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px 20px 0;
  }
  .repeat .segmented {
    align-self: start;
  }
  .repeat p {
    margin: 0;
    font-size: 13px;
  }
  .space {
    padding: 12px 6px 0;
    font-size: 13px;
  }
  .bar {
    height: 4px;
    margin-top: 6px;
    border-radius: 2px;
    background: var(--selected);
    overflow: hidden;
  }
  .bar div {
    height: 100%;
    background: var(--text);
    transition: width 220ms cubic-bezier(0.2, 0, 0, 1);
  }
  .sending {
    min-height: 1.5em;
    margin-top: 6px;
    opacity: 0;
    transition: opacity 200ms ease;
  }
  .sending.on {
    opacity: 1;
  }
  .editor {
    display: flex;
    flex-direction: column;
    gap: 20px;
    min-width: 0;
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 14px 20px;
    border-bottom: 1px solid var(--line);
  }
  header div {
    flex: 1;
  }
  h2 {
    margin: 0;
  }
  ol {
    max-height: 300px;
    overflow: auto;
    padding: 6px 12px;
  }
  ol li {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 40px;
    animation: enter 220ms cubic-bezier(0.2, 0, 0, 1);
  }
  ol li + li {
    border-top: 1px solid var(--line);
  }
  .none,
  .foot {
    padding: 0 8px;
  }
  .foot {
    padding: 0 20px 14px;
    font-size: 13px;
  }
  .number {
    width: 26px;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .kind {
    width: 130px;
  }
  .what {
    flex: 1;
  }
  kbd {
    padding: 3px 9px;
    background: var(--cap);
    border: 1px solid var(--line);
    border-radius: 6px;
    font: inherit;
  }
  .small {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    padding: 0;
    background: none;
    border-color: transparent;
    color: var(--muted);
  }
  .small:hover {
    background: var(--hover);
    color: var(--text);
  }
  .add {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 16px 20px;
  }
  .line {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  input[type="number"] {
    width: 84px;
    padding: 4px 8px;
    background: var(--bg);
    border: 1px solid var(--line);
    border-radius: 8px;
    user-select: text;
  }
</style>
