<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    title: string;
    /** The window cannot be left now. */
    busy?: boolean;
    onclose: () => void;
    children: Snippet;
    buttons: Snippet;
  }
  let { title, busy = false, onclose, children, buttons }: Props = $props();
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && !busy && onclose()} />

<!-- the title bar stays free -->
<div class="back">
  <div class="card window enter" role="dialog" aria-modal="true" aria-label={title}>
    <h2>{title}</h2>
    {@render children()}
    <div class="buttons">{@render buttons()}</div>
  </div>
</div>

<style>
  .back {
    position: fixed;
    inset: var(--bar) 0 0;
    z-index: 1;
    display: grid;
    place-items: center;
    background: rgb(0 0 0 / 0.5);
    animation: appear 160ms ease;
  }
  @keyframes appear {
    from {
      opacity: 0;
    }
  }
  .window {
    display: flex;
    flex-direction: column;
    gap: 14px;
    width: min(560px, calc(100vw - 48px));
    max-height: calc(100vh - var(--bar) - 48px);
    padding: 20px 24px;
    box-shadow: 0 12px 40px rgb(0 0 0 / 0.5);
  }
  h2 {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
  }
</style>
