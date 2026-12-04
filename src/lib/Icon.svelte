<script lang="ts">
  const paths = {
    keys: "M3 6h18v12H3z M7 10h.01 M11 10h.01 M15 10h.01 M18 10h.01 M8 14h8",
    lights: "M12 3v2 M12 19v2 M4.2 7.5l1.8 1 M18 15.5l1.8 1 M4.2 16.5l1.8-1 M18 8.5l1.8-1 M12 8a4 4 0 1 0 0 8a4 4 0 1 0 0-8",
    macros: "M4 6h7 M4 12h11 M4 18h5 M18 14v6 M15 17h6",
    profiles: "M5 4h10l4 4v12H5z M9 4v5h6 M9 20v-6h6v6",
    up: "M7 14l5-5 5 5",
    down: "M7 10l5 5 5-5",
    device: "M9 3v5 M15 3v5 M6 8h12v4a6 6 0 0 1-12 0z M12 18v3",
    minimize: "M6 12h12",
    maximize: "M6.5 6.5h11v11h-11z",
    close: "M7 7l10 10 M17 7L7 17",
  };
  let { name }: { name: keyof typeof paths } = $props();
</script>

<svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true"><path d={paths[name]} /></svg>

<style>
  path {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
