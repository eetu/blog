<script lang="ts">
  import { resolve } from "$app/paths";

  import type { PostSummary } from "../api.ts";
  import { themeOf } from "../themes.ts";
  import Byline from "./Byline.svelte";
  import Swatches from "./Swatches.svelte";

  type Props = { post: PostSummary; slug: string; lead?: boolean };

  let { post, slug, lead = false }: Props = $props();
</script>

<a
  class={["halo-card", { lead }]}
  data-post-theme={post.theme}
  href={resolve("/posts/[slug]", { slug })}
>
  <div class="colours"><Swatches swatches={themeOf(post.theme).swatches} seed={post.id} /></div>
  <div class="text">
    <h2>{post.title}</h2>
    <p class="excerpt">{post.excerpt}</p>
    <div class="quiet"><Byline {post} /></div>
  </div>
</a>

<style>
  .halo-card {
    display: flex;
    flex-direction: column;
    overflow: hidden;
    padding: 0;
    color: var(--halo-text-main);
    text-decoration: none;
  }

  .colours {
    height: 8.5rem;
    transition: height 0.25s ease;
  }

  .halo-card:hover .colours {
    height: 7.5rem;
  }

  .text {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 0.6rem;
    padding: 1.25rem;
  }

  h2 {
    margin: 0;
    font-size: 1.25rem;
    transition: color var(--halo-d-fast);
  }

  .halo-card:hover h2 {
    color: var(--halo-accent-ink);
  }

  .excerpt {
    display: -webkit-box;
    flex: 1;
    margin: 0;
    overflow: hidden;
    font-size: 0.9375rem;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 3;
    line-clamp: 3;
  }

  @media (min-width: 760px) {
    .lead {
      grid-column: 1 / -1;
      flex-direction: row;
      min-height: clamp(19rem, 24vw, 27rem);
    }

    .lead .colours,
    .lead:hover .colours {
      flex: 0 0 42%;
      height: auto;
    }

    .lead .text {
      justify-content: center;
      padding: 2rem 2.25rem;
    }

    .lead h2 {
      font-size: 1.9rem;
    }

    .lead .excerpt {
      max-width: 44rem;
      flex: none;
      font-size: 1.0625rem;
    }
  }
</style>
