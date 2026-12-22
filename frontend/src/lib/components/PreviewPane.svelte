<script lang="ts">
  import { api, messageOf } from "../api.ts";
  import type { Editor } from "../editor.svelte.ts";
  import PostView from "./PostView.svelte";

  type Props = { editor: Editor };

  let { editor }: Props = $props();

  const DELAY_MS = 250;

  let html = $state("");
  let error = $state<string | null>(null);

  $effect(() => {
    const body = editor.body;
    let stale = false;
    const timer = setTimeout(
      async () => {
        try {
          const rendered = await api.preview(body);
          if (!stale) {
            html = rendered;
            error = null;
          }
        } catch (e) {
          if (!stale) {
            error = messageOf(e);
          }
        }
      },
      html ? DELAY_MS : 0,
    );
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  });
</script>

<section aria-label="preview" data-post-theme={editor.theme}>
  {#if error}
    <p role="alert">no preview: {error}</p>
  {/if}
  <PostView title={editor.title} theme={editor.theme} {html} />
</section>

<style>
  section {
    min-width: 0;
    min-height: 0;
    overflow-y: auto;
    background: var(--halo-body);
  }

  p {
    margin: 0;
    padding: 0.6rem 1.25rem;
    color: var(--halo-danger);
    font-size: 0.875rem;
  }
</style>
