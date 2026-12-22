<script lang="ts">
  import Globe from "@lucide/svelte/icons/globe";
  import Lock from "@lucide/svelte/icons/lock";

  import type { PostSummary } from "../api.ts";
  import { formatDate } from "../format.ts";
  import { session } from "../session.svelte.ts";

  type Props = { post: PostSummary };

  let { post }: Props = $props();
</script>

<p>
  <span>{post.author}</span>
  {#if post.published_at}
    <time datetime={post.published_at}>{formatDate(post.published_at)}</time>
  {/if}
  <span>{post.minutes} min</span>
  {#if session.user}
    <span class="who">
      {#if post.public}
        <Globe />public
      {:else}
        <Lock />members only
      {/if}
    </span>
  {/if}
</p>

<style>
  p {
    display: flex;
    flex-wrap: wrap;
    gap: 0.2rem 0.6rem;
    margin: 0;
    font: 500 0.8125rem / 1.5 var(--halo-font-heading);
  }

  p > :global(* + *)::before {
    content: "·";
    margin-right: 0.6rem;
  }

  .who {
    display: inline-flex;
    align-items: center;
  }

  .who :global(svg) {
    width: 0.8rem;
    height: 0.8rem;
    margin-right: 0.3rem;
  }
</style>
