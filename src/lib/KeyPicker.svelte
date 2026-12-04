<script lang="ts">
  import { t, type TextKey } from "../i18n";
  import { codeName, type ActionGroup } from "./keycodes";

  interface Props {
    groups: ActionGroup[];
    /** Open group. */
    group: string;
    /** The code in use now. */
    current?: number;
    onpick: (code: number) => void;
  }
  let { groups, group = $bindable(), current, onpick }: Props = $props();

  let query = $state("");

  const plain = (text: string) =>
    text
      .normalize("NFD")
      .replace(/\p{M}/gu, "")
      .toLowerCase();
  const found = $derived.by(() => {
    const wanted = plain(query.trim());
    if (!wanted) return (groups.find((g) => g.id === group) ?? groups[0]).codes;
    return groups.flatMap((g) => g.codes).filter((code) => plain(codeName(code)).includes(wanted));
  });
</script>

<input class="search" type="search" placeholder={t("keys.search")} aria-label={t("keys.search")} bind:value={query} />
{#if !query.trim()}
  <div class="groups">
    {#each groups as g (g.id)}
      <button class="pill" aria-pressed={group === g.id} onclick={() => (group = g.id)}>
        {t(`group.${g.id}` as TextKey)}
      </button>
    {/each}
  </div>
{/if}
{#key query.trim() ? "search" : group}
  <div class="actions enter">
    {#each found as code (code)}
      <button class="action" aria-pressed={current === code} onclick={() => onpick(code)}>{codeName(code)}</button>
    {:else}
      <p class="muted">{t("keys.search.empty")}</p>
    {/each}
  </div>
{/key}

<style>
  .search {
    width: 100%;
    padding: 7px 12px;
    background: var(--bg);
    border: 1px solid var(--line);
    border-radius: 8px;
    user-select: text;
  }
  .groups,
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .pill {
    padding: 2px 10px;
    border-color: transparent;
    background: none;
    border-radius: 999px;
    color: var(--muted);
    font-size: 13px;
  }
  .pill:hover {
    color: var(--text);
  }
  .pill[aria-pressed="true"] {
    background: var(--selected);
    color: var(--text);
  }
  .action {
    min-width: 40px;
  }
  .action[aria-pressed="true"] {
    background: var(--text);
    border-color: var(--text);
    color: var(--bg);
  }
</style>
