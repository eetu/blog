<script lang="ts">
  import Monitor from "@lucide/svelte/icons/monitor";
  import Moon from "@lucide/svelte/icons/moon";
  import Sun from "@lucide/svelte/icons/sun";

  import { mode } from "../mode.svelte.ts";

  const OPTIONS = [
    { value: "light", Icon: Sun },
    { value: "dark", Icon: Moon },
    { value: "auto", Icon: Monitor },
  ] as const;
</script>

<div class="modes" role="group" aria-label="theme">
  {#each OPTIONS as { value, Icon } (value)}
    <button
      type="button"
      class={["btn", { primary: mode.current === value }]}
      aria-pressed={mode.current === value}
      onclick={() => mode.set(value)}
    >
      <Icon />{value}
    </button>
  {/each}
</div>

<style>
  .modes {
    display: flex;
    gap: 0.4rem;
  }

  .btn {
    flex: 1;
    justify-content: center;
    padding: 0 0.6rem;
  }
</style>
