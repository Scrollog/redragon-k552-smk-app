<script lang="ts">
  import { t, tOr } from "../i18n";
  import type { Backend } from "../lib/backend";
  import type { AppState } from "../lib/bindings/AppState";

  let { state, backend }: { state: Exclude<AppState, { status: "connected" }>; backend: Backend } = $props();
</script>

<section class="card">
  {#if state.status === "searching"}
    <h2>{t("searching.title")}</h2>
    <ul>
      <li>{t("searching.cable")}</li>
      <li>{t("searching.switch")}</li>
      <li>{t("searching.firmware")}</li>
    </ul>
  {:else if state.status === "reading"}
    <h2>{t("reading.title")}</h2>
    <p>{t("reading.text")}</p>
  {:else if state.status === "restarting"}
    <h2>{t("restarting.title")}</h2>
    <p>{t("restarting.text")}</p>
  {:else if state.status === "choose"}
    <h2>{t("choose.title")}</h2>
    <p>{t("choose.text")}</p>
    {#each state.devices as device, i (device.id)}
      <div class="device">
        <span>{i + 1}. {device.name}</span>
        <button onclick={() => backend.chooseDevice(device.id)}>{t("choose.use")}</button>
      </div>
    {/each}
  {:else}
    <h2>{t("failed.title")}</h2>
    <p>{tOr(`error.${state.code}`, state.detail)}</p>
    <p class="muted">{t("failed.detail")}: {state.detail}</p>
    <button class="primary" onclick={() => backend.reload()}>{t("retry")}</button>
  {/if}
</section>

<style>
  section {
    max-width: 520px;
    margin: 12vh auto 0;
    padding: 24px;
  }
  p {
    margin-bottom: 12px;
  }
  ul {
    margin: 0;
    padding-left: 18px;
    color: var(--muted);
  }
  li + li {
    margin-top: 6px;
  }
  .device {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 8px 0;
  }
</style>
