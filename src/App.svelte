<script lang="ts">
  import { onMount } from "svelte";
  import { t, tOr } from "./i18n";
  import { asFailure, type Backend } from "./lib/backend";
  import type { AppState } from "./lib/bindings/AppState";
  import type { Failure } from "./lib/bindings/Failure";
  import type { Key } from "./lib/bindings/Key";
  import Dialog from "./lib/Dialog.svelte";
  import Icon from "./lib/Icon.svelte";
  import Connection from "./screens/Connection.svelte";
  import Device from "./screens/Device.svelte";
  import Keys from "./screens/Keys.svelte";
  import Lights from "./screens/Lights.svelte";
  import Macros from "./screens/Macros.svelte";
  import Profiles from "./screens/Profiles.svelte";

  let { backend }: { backend: Backend } = $props();

  let layout = $state<Key[]>([]);
  let factory = $state<Record<string, number>[]>([]);
  let app = $state<AppState>({ status: "searching" });
  let screen = $state<"keys" | "lights" | "macros" | "profiles" | "device">("keys");
  let keysStart = $state<string | undefined>();
  let failure = $state<Failure | null>(null);

  const screens = [
    ["keys", t("nav.keys")],
    ["lights", t("nav.lights")],
    ["macros", t("nav.macros")],
    ["profiles", t("nav.profiles")],
    ["device", t("nav.device")],
  ] as const;

  function open(next: typeof screen, start?: string) {
    keysStart = start;
    screen = next;
  }

  const fail = (error: unknown) => (failure = asFailure(error));

  // saving and undoing take a moment: one at a time
  let busy = $state(false);
  let done = $state("");
  let asking = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;

  /** Returns whether it worked. */
  async function run(action: () => Promise<void>, message = ""): Promise<boolean> {
    if (busy) return false;
    busy = true;
    await attempt(action());
    busy = false;
    if (failure) return false;
    clearTimeout(timer);
    done = message;
    timer = setTimeout(() => (done = ""), 3000);
    return true;
  }

  async function leave(first?: () => Promise<void>) {
    if (first && !(await run(first))) {
      asking = false; // the error explains why
      return;
    }
    await attempt(backend.quit());
  }

  async function attempt(action: Promise<void>) {
    failure = null;
    try {
      await action;
    } catch (error) {
      fail(error);
    }
  }

  onMount(() => {
    let stop: (() => void) | undefined;
    let closed = false;
    let heard = false;
    (async () => {
      // listen first, so that no change is lost between the two calls
      const unlisten = await backend.onState((next) => {
        heard = true;
        app = next;
      });
      if (closed) return unlisten();
      stop = unlisten;
      const unask = await backend.onAskClose(() => (asking = true));
      stop = () => (unlisten(), unask());
      if (closed) return stop();
      [layout, factory] = await Promise.all([backend.layout(), backend.factory()]);
      const now = await backend.state();
      if (!heard) app = now;
    })();
    return () => {
      closed = true;
      stop?.();
    };
  });
</script>

<aside>
  <div class="brand" data-tauri-drag-region>{t("app.name")}</div>
  <nav style:--index={screens.findIndex(([id]) => id === screen)}>
    {#each screens as [id, name]}
      <button class="item" aria-current={screen === id ? "page" : undefined} onclick={() => open(id)}>
        <Icon name={id} />{name}
      </button>
    {/each}
  </nav>
  <div class="status {app.status}" role="status">{t(`status.${app.status}`)}</div>
</aside>

<div class="content">
  <header data-tauri-drag-region>
    <h1 data-tauri-drag-region>{t(`nav.${screen}`)}</h1>
    {#if app.status === "connected" && app.keyboard.unsaved}
      <div class="unsaved enter" title={t("unsaved.hint")}>
        <span>{t("unsaved")}</span>
        <button disabled={busy} onclick={() => run(() => backend.discard())}>{t("discard")}</button>
        <button class="primary" disabled={busy} onclick={() => run(() => backend.save(false), t("saved"))}>{t("save")}</button>
      </div>
    {/if}
    <div class="done" role="status">{#if done}<span class="enter">{done}</span>{/if}</div>
    <div class="window">
      <button aria-label={t("window.minimize")} onclick={() => backend.window("minimize")}><Icon name="minimize" /></button>
      <button aria-label={t("window.maximize")} onclick={() => backend.window("toggleMaximize")}><Icon name="maximize" /></button>
      <button class="quit" aria-label={t("window.close")} onclick={() => backend.window("close")}><Icon name="close" /></button>
    </div>
  </header>

  <main>
    {#if app.status === "connected" && app.keyboard.restorable}
      <div class="notice wide">
        <span>{t("restore.text")}</span>
        <button class="primary" onclick={() => attempt(backend.restore(true))}>{t("restore.yes")}</button>
        <button onclick={() => attempt(backend.restore(false))}>{t("restore.no")}</button>
      </div>
    {/if}

    {#key app.status === "connected" ? screen : app.status}
      <div class="enter">
        {#if app.status !== "connected"}
          <Connection state={app} {backend} />
        {:else if screen === "keys"}
          <Keys keyboard={app.keyboard} {layout} {factory} {backend} {attempt} start={keysStart} onlights={() => open("lights")} />
        {:else if screen === "lights"}
          <Lights keyboard={app.keyboard} {layout} {backend} {attempt} onfail={fail} />
        {:else if screen === "macros"}
          <Macros keyboard={app.keyboard} {layout} {backend} onfail={fail} onplace={() => open("keys", "macros")} />
        {:else if screen === "profiles"}
          <Profiles {backend} {attempt} />
        {:else}
          <Device keyboard={app.keyboard} {backend} {run} {busy} />
        {/if}
      </div>
    {/key}
  </main>

  {#if failure}
    <div class="notice bad toast" role="alert">
      <span>{tOr(`error.${failure.code}`, failure.detail)}</span>
      <button onclick={() => (failure = null)}>{t("close")}</button>
    </div>
  {/if}
</div>

{#if asking}
  <Dialog title={t("closing.title")} {busy} onclose={() => (asking = false)}>
    <p>{t("closing.text")}</p>
    {#snippet buttons()}
      <button disabled={busy} onclick={() => (asking = false)}>{t("cancel")}</button>
      <button disabled={busy} onclick={() => leave()}>{t("closing.leave")}</button>
      <button disabled={busy} onclick={() => leave(() => backend.discard())}>{t("closing.discard")}</button>
      <button class="primary" disabled={busy} onclick={() => leave(() => backend.save(false))}>{t("closing.save")}</button>
    {/snippet}
  </Dialog>
{/if}

<style>
  :global(#app) {
    display: grid;
    grid-template-columns: 208px 1fr;
  }
  aside {
    display: flex;
    flex-direction: column;
    background: var(--side);
    border-right: 1px solid var(--line);
  }
  .brand {
    height: var(--bar);
    padding: 0 18px;
    line-height: var(--bar);
    font-weight: 600;
  }
  nav {
    position: relative;
    display: flex;
    flex-direction: column;
    padding: 8px;
    flex: 1;
  }
  /* slides to the chosen screen */
  nav::before {
    content: "";
    position: absolute;
    inset: 8px 8px auto;
    height: 34px;
    border-radius: 8px;
    background: var(--selected);
    transform: translateY(calc(34px * var(--index)));
    transition: transform 220ms cubic-bezier(0.2, 0, 0, 1);
  }
  .item {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 34px;
    padding: 0 10px;
    background: none;
    border: 0;
    color: var(--muted);
    text-align: left;
  }
  .item:hover,
  .item[aria-current] {
    color: var(--text);
  }
  .status {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 14px 18px;
    border-top: 1px solid var(--line);
    color: var(--muted);
    font-size: 13px;
  }
  .status::before {
    content: "";
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--warn);
    transition: background 250ms ease;
  }
  .status.connected::before {
    background: var(--ok);
  }
  .status.failed::before {
    background: var(--bad);
  }
  .status.searching::before,
  .status.reading::before,
  .status.restarting::before {
    animation: pulse 1.4s ease-in-out infinite;
  }
  @keyframes pulse {
    50% {
      opacity: 0.3;
    }
  }
  .content {
    position: relative;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: var(--bar);
    flex: none;
    padding-left: 24px;
  }
  h1 {
    flex: 1;
    line-height: var(--bar);
  }
  .window {
    display: flex;
    height: 100%;
  }
  .window button {
    display: grid;
    place-items: center;
    width: 46px;
    padding: 0;
    background: none;
    border: 0;
    border-radius: 0;
    color: var(--muted);
  }
  .window button:hover {
    background: var(--hover);
    color: var(--text);
  }
  .window .quit:hover {
    background: #c42b1c;
    color: #fff;
  }
  main {
    flex: 1;
    overflow: auto;
    padding: 16px 24px 24px;
  }
  .wide {
    max-width: 1200px;
    margin: 0 auto 16px;
  }
  .notice span {
    flex: 1;
  }
  .unsaved span {
    color: var(--warn);
  }
  .unsaved {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-right: 16px;
  }
  .unsaved button {
    padding: 2px 12px;
  }
  .done {
    margin-right: 16px;
    color: var(--ok);
  }
  .toast {
    position: absolute;
    left: 50%;
    bottom: 20px;
    max-width: calc(100% - 48px);
    background: var(--cap);
    box-shadow: 0 8px 28px rgb(0 0 0 / 0.4);
    translate: -50% 0;
  }
</style>
