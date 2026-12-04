<script lang="ts">
  import { onMount } from "svelte";
  import { chooseLanguage, chosenLanguage, languageNames, t, tOr, type TextKey } from "../i18n";
  import type { Backend } from "../lib/backend";
  import type { Keyboard } from "../lib/bindings/Keyboard";
  import Dialog from "../lib/Dialog.svelte";

  interface Props {
    keyboard: Keyboard;
    backend: Backend;
    /** Returns whether it worked. */
    run: (action: () => Promise<void>, message?: string) => Promise<boolean>;
    busy: boolean;
  }
  let { keyboard, backend, run, busy }: Props = $props();

  // the bits of the regions, in the order of the protocol
  const parts = [2, 4, 8, 1];
  let asking = $state<"restart" | "reset" | "number" | null>(null);
  let mask = $state(15);

  function askReset() {
    mask = 15;
    asking = "reset";
  }

  async function confirm(action: () => Promise<void>, message?: string) {
    await run(action, message);
    asking = null; // an error is shown below
  }

  onMount(() => {
    void backend.watchLights(true);
    return () => void backend.watchLights(false);
  });

  const unsaved = $derived.by(() => {
    const list = parts.filter((bit) => (keyboard.status?.unsaved ?? 0) & bit);
    return list.map((bit) => t(`device.reset.part.${bit}` as TextKey)).join(", ");
  });
  const macros = $derived(
    keyboard.macros
      ? t("device.macros.value", { used: keyboard.macros.filter((m) => m.some((s) => s.do !== "repeat")).length, total: keyboard.macros.length })
      : t("device.macros.unreadable"),
  );
  const backup = $derived.by(() => {
    const b = keyboard.backup;
    if (b.state === "created") return t("device.backup.created", { file: b.file });
    if (b.state === "failed") return t("device.backup.failed", { detail: b.detail });
    return t("device.backup.exists");
  });
  const lights = $derived(keyboard.lights);
  const AUTO = "auto";
</script>

{#snippet row(name: string, value: string)}
  <div><span>{name}</span><span class="muted value">{value}</span></div>
{/snippet}

<div class="page">
  <section>
    <h2>{t("device.title")}</h2>
    <div class="card rows">
      {@render row(t("device.firmware"), keyboard.firmware)}
      {@render row(t("device.protocol"), String(keyboard.protocol))}
      {@render row(t("device.macros"), macros)}
      {@render row(t("device.backup"), backup)}
      {#if keyboard.status}
        {@render row(t("device.unsaved"), unsaved || t("device.unsaved.none"))}
        {@render row(t("device.win"), keyboard.status.win_locked ? t("device.win.locked") : t("device.win.free"))}
        <div>
          <span>{t("device.number")}<small class="muted">{t("device.number.hint")}</small></span>
          {#if keyboard.number}
            <span class="muted value">{keyboard.number}</span>
          {:else}
            <button disabled={busy} onclick={() => (asking = "number")}>{t("device.number.do")}</button>
          {/if}
        </div>
      {/if}
      <div>
        <span>{t("device.reload.label")}</span>
        <button onclick={() => backend.reload()}>{t("device.reload")}</button>
      </div>
      <label>
        <span>{t("device.language")}</span>
        <!-- the screens open again in the new language -->
        <select value={chosenLanguage() ?? AUTO} onchange={(e) => chooseLanguage(e.currentTarget.value === AUTO ? null : e.currentTarget.value)}>
          <option value={AUTO}>{t("device.language.auto")}</option>
          {#each Object.entries(languageNames) as [tag, name] (tag)}
            <option value={tag}>{name}</option>
          {/each}
        </select>
      </label>
    </div>
  </section>

  <section>
    <h2>{t("device.lights")}</h2>
    <div class="card rows">
      {@render row(t("device.state"), lights.on ? t("device.lights.on") : t("device.lights.off"))}
      {@render row(t("device.effect"), tOr(`effect.${lights.effect}`, t("effect.other", { n: lights.effect })))}
      {@render row(t("device.brightness"), `${Math.round((lights.brightness / 255) * 100)}%`)}
      {@render row(t("device.speed"), `${lights.speed} / 16`)}
      <div>
        <span>{t("device.color")}</span>
        <span class="muted"><span class="swatch" style:background={lights.color}></span>{lights.color}</span>
      </div>
    </div>
  </section>

  <section>
    <h2>{t("device.actions")}</h2>
    <div class="card rows">
      <div>
        <span>{t("device.save_all")}<small class="muted">{t("device.save_all.hint")}</small></span>
        <button disabled={busy} onclick={() => run(() => backend.save(true), t("saved"))}>{t("device.save_all.do")}</button>
      </div>
      <div>
        <span>{t("device.restart")}<small class="muted">{t("device.restart.hint")}</small></span>
        <button disabled={busy} onclick={() => (asking = "restart")}>{t("device.restart.do")}</button>
      </div>
      <div>
        <span>{t("device.reset")}<small class="muted">{t("device.reset.hint")}</small></span>
        <button disabled={busy} onclick={askReset}>{t("device.reset.do")}</button>
      </div>
    </div>
  </section>

  <section>
    <h2>{t("device.recovery.title")}</h2>
    <p class="muted">{t("device.recovery.text")}</p>
  </section>
</div>

{#if asking === "number"}
  <Dialog title={t("device.number.sure")} {busy} onclose={() => (asking = null)}>
    <p>{t("device.number.text")}</p>
    {#snippet buttons()}
      <button disabled={busy} onclick={() => (asking = null)}>{t("cancel")}</button>
      <button class="primary" disabled={busy} onclick={() => confirm(() => backend.giveNumber())}>{t("device.number.do")}</button>
    {/snippet}
  </Dialog>
{:else if asking === "restart"}
  <Dialog title={t("device.restart.sure")} {busy} onclose={() => (asking = null)}>
    <p>{t("device.restart.text")}</p>
    {#if keyboard.unsaved}<p class="notice">{t("device.restart.lost")}</p>{/if}
    {#snippet buttons()}
      <button disabled={busy} onclick={() => (asking = null)}>{t("cancel")}</button>
      <button class="primary" disabled={busy} onclick={() => confirm(() => backend.restart())}>{t("device.restart.do")}</button>
    {/snippet}
  </Dialog>
{:else if asking === "reset"}
  <Dialog title={t("device.reset.sure")} {busy} onclose={() => (asking = null)}>
    <p>{t("device.reset.text")}</p>
    <div>
      {#each parts as bit (bit)}
        <label class="part">
          <input type="checkbox" checked={(mask & bit) !== 0} onchange={() => (mask ^= bit)} />
          {t(`device.reset.part.${bit}` as TextKey)}
        </label>
      {/each}
    </div>
    <p class="muted">{t("device.reset.backup")}</p>
    {#snippet buttons()}
      <button disabled={busy} onclick={() => (asking = null)}>{t("cancel")}</button>
      <button class="danger" disabled={busy || mask === 0} onclick={() => confirm(() => backend.factoryReset(mask), t("device.reset.done"))}>
        {t("device.reset.confirm")}
      </button>
    {/snippet}
  </Dialog>
{/if}

<style>
  small {
    display: block;
    font-size: 12px;
  }
  .part {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 4px 0;
  }
  .part input {
    accent-color: var(--text);
  }
  select {
    padding: 5px 10px;
    background: var(--bg);
    color: var(--text);
    border: 1px solid var(--line);
    border-radius: 8px;
    font: inherit;
  }
  .value {
    text-align: right;
    overflow-wrap: anywhere;
  }
</style>
