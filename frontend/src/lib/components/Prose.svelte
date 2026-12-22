<script lang="ts">
  type Props = {
    /** Rendered and sanitized by the backend (backend/src/markdown.rs). */
    html: string;
  };

  let { html }: Props = $props();
</script>

<div class="prose">
  <!-- biome-ignore lint/nursery/noSvelteAtHtmlTags: the backend sanitizes it with ammonia -->
  {@html html}
</div>
