<script lang="ts">
  import type { Snippet } from "svelte";
  import type { ClassValue } from "svelte/elements";

  type Props = {
    id: string;
    label: string;
    class?: ClassValue;
    /** What the button shows. */
    face: Snippet;
    children: Snippet<[close: () => void]>;
  };

  let { id, label, class: looks, face, children }: Props = $props();

  let panel = $state<HTMLElement>();

  const close = () => panel?.hidePopover();
</script>

<button type="button" class={["btn", looks]} popovertarget={id} aria-label={label} title={label}>
  {@render face()}
</button>

<!-- A popover closes on Escape and on a click outside, and gives the focus back. -->
<div {id} popover bind:this={panel}> {@render children(close)} </div>

<style>
  div {
    position: fixed;
    inset: auto;
    position-area: bottom span-left;
    position-try-fallbacks: flip-inline;
    width: 17rem;
    max-width: calc(100vw - 1rem);
    margin: 0.35rem 0;
    padding: 0.9rem;
    border: 0;
    border-radius: var(--halo-radius);
    background: var(--halo-bg-main);
    color: var(--halo-text-main);
    box-shadow: 0 6px 24px rgb(0 0 0 / 0.22);
    font-size: 0.875rem;
  }

  div:popover-open {
    display: grid;
    gap: 0.5rem;
  }

  div :global(.item) {
    justify-content: flex-start;
    width: 100%;
    padding: 0 0.4rem;
  }

  div :global(hr) {
    width: 100%;
    margin: 0.3rem 0 0;
    border: 0;
    border-top: 1px solid var(--halo-border);
  }
</style>
