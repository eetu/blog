<script lang="ts">
  import type { Snippet } from "svelte";

  import { themeOf } from "../themes.ts";
  import Prose from "./Prose.svelte";

  type Props = { title: string; theme: string; html: string; byline?: Snippet };

  let { title, theme, html, byline }: Props = $props();
</script>

<!-- A post as readers see it. The editor's preview is this same component. -->
<article data-post-theme={theme}>
  <header>
    <div class="column">
      <h1>{title || "untitled"}</h1>
      {@render byline?.()}
    </div>
    <div class="strip" aria-hidden="true">
      {#each themeOf(theme).swatches as swatch (swatch)}
        <span style:background={swatch}></span>
      {/each}
    </div>
  </header>
  <div class="column body">
    <Prose {html} />
  </div>
</article>

<style>
  article {
    background: var(--halo-body);
    color: var(--halo-text-main);
  }

  header {
    background: var(--blog-band);
    color: var(--blog-on-band);
  }

  .column {
    max-width: calc(var(--blog-measure) + 2 * var(--blog-gutter));
    margin: 0 auto;
    padding: 0 var(--blog-gutter);
  }

  header .column {
    padding-block: clamp(2rem, 7vw, 4.5rem) clamp(1.5rem, 4vw, 2.5rem);
  }

  h1 {
    margin: 0 0 1rem;
    font-size: clamp(1.8rem, 5vw, 2.9rem);
    letter-spacing: -0.02em;
    overflow-wrap: break-word;
  }

  .strip {
    display: flex;
    height: 0.6rem;
  }

  .strip span {
    flex: 1;
  }

  .strip span:first-child {
    flex: 3;
  }

  .body {
    max-width: calc(var(--blog-wide) + 2 * var(--blog-gutter));
    padding-block: clamp(1.75rem, 5vw, 3rem) 5rem;
  }
</style>
