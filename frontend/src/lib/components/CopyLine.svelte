<script lang="ts">
  import Check from "@lucide/svelte/icons/check";
  import Copy from "@lucide/svelte/icons/copy";

  type Props = { text: string };

  let { text }: Props = $props();

  let copied = $state(false);

  const copy = async () => {
    await navigator.clipboard.writeText(text);
    copied = true;
    setTimeout(() => (copied = false), 1500);
  };
</script>

<div class="line">
  <code>{text}</code>
  <button type="button" class="btn bare icon" onclick={copy} aria-label="copy: {text}">
    {#if copied}
      <Check />
    {:else}
      <Copy />
    {/if}
  </button>
  <span class="told" role="status">{copied ? "copied" : ""}</span>
</div>

<style>
  .line {
    display: flex;
    align-items: center;
    border-radius: var(--halo-radius);
    background: var(--halo-bg-main);
    box-shadow: var(--halo-shadow);
  }

  code {
    flex: 1;
    min-width: 0;
    padding: 0.7rem 0 0.7rem 0.9rem;
    overflow-x: auto;
    font:
      0.85rem / 1.5 ui-monospace,
      "SF Mono",
      Menlo,
      Consolas,
      monospace;
    white-space: pre;
  }

  .told {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
</style>
