<script lang="ts">
  import { onMount } from "svelte";
  import { locale, t } from "../i18n";
  import type { Backend } from "../lib/backend";
  import type { Choice } from "../lib/bindings/Choice";
  import type { Files } from "../lib/bindings/Files";
  import type { Preview } from "../lib/bindings/Preview";
  import Dialog from "../lib/Dialog.svelte";
  import { codeName, macroCode, stepText } from "../lib/keycodes";

  interface Props {
    backend: Backend;
    attempt: (action: Promise<void>) => Promise<void>;
  }
  let { backend, attempt }: Props = $props();

  let files = $state<Files | null>(null);
  let name = $state("");
  let naming = $state(false); // the dialog that asks for the name of a new profile
  // the keyboard is slow: one thing at a time
  let busy = $state(false);
  // a delete or a replace waits for a second click
  let sure = $state<string | null>(null);
  let opened = $state<{ choice: Choice; name: string; preview: Preview } | null>(null);
  let applying = $state(false);
  let message = $state("");

  async function run(action: () => Promise<string | void>) {
    if (busy) return;
    busy = true;
    sure = null;
    message = "";
    await attempt(
      (async () => {
        const done = await action();
        if (done) message = done;
      })(),
    );
    await refresh();
    busy = false;
  }

  // on failure the list stays as it was: the error is already on screen
  async function refresh() {
    try {
      files = await backend.listFiles();
    } catch (error) {
      await attempt(Promise.reject(error));
    }
  }

  const add = () =>
    run(async () => {
      await backend.addProfile(name);
      name = "";
      naming = false;
      return t("profiles.added");
    });

  const open = (choice: Choice, name: string) =>
    run(async () => void (opened = { choice, name, preview: await backend.previewFile(choice) }));

  const apply = () =>
    run(async () => {
      const { choice, name } = opened!;
      applying = true;
      await backend.loadFile(choice).finally(() => (applying = false));
      opened = null;
      return t("profiles.applied", { name });
    });

  const importFile = () =>
    run(async () => {
      const file = await backend.importProfile();
      if (!file) return;
      const found = (await backend.listFiles()).profiles.find((p) => p.file === file);
      return t("profiles.imported", { name: found?.name ?? file });
    });

  const exportFile = (file: string) => run(async () => ((await backend.exportProfile(file)) ? t("profiles.exported") : undefined));

  function twice(id: string, action: () => Promise<string | void>) {
    if (sure === id) void run(action);
    else sure = id;
  }

  function when(created: string): string {
    const date = new Date(created.replace(/T(\d\d)-(\d\d)-(\d\d)Z$/, "T$1:$2:$3Z"));
    return isNaN(date.getTime()) ? created : date.toLocaleString(locale, { dateStyle: "short", timeStyle: "short" });
  }

  const changes = (p: Preview) =>
    [
      p.keys && t("profiles.change.keys", { n: p.keys }),
      p.colors && t("profiles.change.colors", { n: p.colors }),
      p.lights && t("profiles.change.lights"),
      p.macros && t("profiles.change.macros"),
    ].filter(Boolean) as string[];

  const focus = (node: HTMLElement) => node.focus();

  onMount(() => void refresh());
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && (sure = null)} />

<div class="page">
  <section>
    <div class="title">
      <h2>{t("profiles.list")}</h2>
      <span class="buttons">
        <button disabled={busy} onclick={() => (naming = true)}>{t("profiles.new")}</button>
        <button disabled={busy} onclick={importFile}>{t("profiles.import")}</button>
      </span>
    </div>
    <div class="card rows">
      {#each files?.profiles ?? [] as p (p.file)}
        <div>
          <span class="what" class:muted={p.name === null}>{p.name ?? t("profiles.unreadable", { file: p.file })}</span>
          <span class="buttons">
            {#if p.name !== null}
              <button disabled={busy} onclick={() => open({ kind: "profile", file: p.file }, p.name!)}>{t("profiles.open")}</button>
              <button
                disabled={busy}
                class:primary={sure === `replace ${p.file}`}
                onclick={() =>
                  twice(`replace ${p.file}`, async () => {
                    await backend.replaceProfile(p.file);
                    return t("profiles.replaced", { name: p.name! });
                  })}>{sure === `replace ${p.file}` ? t("profiles.replace.sure") : t("profiles.replace")}</button
              >
              <button disabled={busy} onclick={() => exportFile(p.file)}>{t("profiles.export")}</button>
            {/if}
            <button
              disabled={busy}
              class:primary={sure === `remove ${p.file}`}
              onclick={() => twice(`remove ${p.file}`, () => backend.removeProfile(p.file))}
              >{sure === `remove ${p.file}` ? t("profiles.remove.sure") : t("profiles.remove")}</button
            >
          </span>
        </div>
      {:else}
        <div class="muted">{t("profiles.none")}</div>
      {/each}
    </div>
    <p class="muted hint" role="status">{message}</p>
  </section>

  <section>
    <div class="title">
      <h2>{t("backups.list")}</h2>
      <button
        disabled={busy}
        onclick={() =>
          run(async () => {
            await backend.addBackup();
            return t("backups.added");
          })}>{t("backups.add")}</button
      >
    </div>
    <div class="card rows">
      {#each files?.backups ?? [] as b (b.file)}
        <div>
          <span class="what">{when(b.created)}</span>
          <button disabled={busy} onclick={() => open({ kind: "backup", file: b.file }, t("backups.name", { date: when(b.created) }))}>
            {t("profiles.open")}
          </button>
        </div>
      {:else}
        <div class="muted">{t("backups.none")}</div>
      {/each}
    </div>
    <p class="muted hint">{t("backups.hint")}</p>
  </section>
</div>

{#if naming}
  <Dialog title={t("profiles.new")} {busy} onclose={() => (naming = false)}>
    <p class="muted">{t("profiles.new.hint")}</p>
    <form
      id="new-profile"
      onsubmit={(e) => {
        e.preventDefault();
        if (name.trim()) void add();
      }}
    >
      <input class="name" maxlength="40" placeholder={t("profiles.name")} aria-label={t("profiles.name")} bind:value={name} use:focus />
    </form>
    {#snippet buttons()}
      <button disabled={busy} onclick={() => (naming = false)}>{t("cancel")}</button>
      <button class="primary" form="new-profile" disabled={busy || !name.trim()}>{t("profiles.add")}</button>
    {/snippet}
  </Dialog>
{/if}

{#if opened}
  {@const list = changes(opened.preview)}
  {@const macros = opened.preview.all_macros.map((steps, n) => ({ n, steps })).filter((m) => m.steps.length)}
  <Dialog title={opened.name} {busy} onclose={() => (opened = null)}>
    <p>{list.length ? t("profiles.changes", { list: list.join(", ") }) : t("profiles.no_change")}</p>
    {#if macros.length}
      <p class="muted">{t("profiles.macros.warning")}</p>
      <dl class="macros">
        {#each macros as m (m.n)}
          <dt>{codeName(macroCode(m.n))}</dt>
          <dd>
            {#each m.steps as step}<kbd>{stepText(step)}</kbd>{" "}{/each}
          </dd>
        {/each}
      </dl>
    {/if}
    <p class="muted">{t("profiles.temporary")}</p>
    {#snippet buttons()}
      <button disabled={busy} onclick={() => (opened = null)}>{t("cancel")}</button>
      <button class="primary" disabled={busy || !list.length} onclick={apply}>{applying ? t("profiles.applying") : t("profiles.apply")}</button>
    {/snippet}
  </Dialog>
{/if}

<style>
  .name {
    width: 100%;
    padding: 7px 12px;
    background: var(--bg);
    border: 1px solid var(--line);
    border-radius: 8px;
    user-select: text;
  }
  .title {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 10px;
  }
  .title h2 {
    margin: 0;
  }
  .what {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .buttons {
    display: flex;
    flex: none;
    gap: 6px;
  }
  .hint {
    min-height: 1.5em;
    margin-top: 8px;
    font-size: 13px;
  }
  .macros {
    overflow: auto;
    min-height: 60px;
    padding-right: 8px;
    line-height: 2;
  }
  kbd {
    padding: 2px 7px;
    background: var(--cap);
    border: 1px solid var(--line);
    border-radius: 6px;
    font: inherit;
    font-size: 13px;
    white-space: nowrap;
  }
</style>
