<script lang="ts">
  import { api, messageOf, type PostSummary } from "#lib/api.ts";
  import PostCard from "#lib/components/PostCard.svelte";
  import { formatDate } from "#lib/format.ts";
  import { session } from "#lib/session.svelte.ts";
  import { resolve } from "$app/paths";

  let posts = $state<PostSummary[]>();
  let error = $state<string | null>(null);

  const drafts = $derived(posts?.filter((post) => !post.published_at) ?? []);
  const published = $derived(posts?.filter((post) => post.published_at) ?? []);

  $effect(() => {
    api.posts().then(
      (list) => (posts = list),
      (e) => (error = messageOf(e)),
    );
  });
</script>

<svelte:head><title>captain's blog</title></svelte:head>

<div class="page">
  {#if error}
    <p role="alert">{error}</p>
  {/if}
  {#if drafts.length > 0}
    <section aria-labelledby="drafts">
      <h2 id="drafts">your drafts</h2>
      <ul>
        {#each drafts as draft (draft.id)}
          <li>
            <a href={resolve("/edit/[id]", { id: draft.id })}>{draft.title || "untitled"}</a>
            <span class="quiet">{formatDate(draft.updated_at)}</span>
          </li>
        {/each}
      </ul>
    </section>
  {/if}
  {#if published.length > 0}
    <div class="grid">
      {#each published as post, i (post.id)}
        {#if post.slug}
          <PostCard {post} slug={post.slug} lead={i === 0} />
        {/if}
      {/each}
    </div>
  {:else if posts}
    <p class="quiet">
      {session.user ? "nothing published yet." : "nothing public yet. sign in for the rest."}
    </p>
  {/if}
</div>

<style>
  .page {
    display: grid;
    gap: 2rem;
    max-width: 112rem;
    margin: 0 auto;
    padding: clamp(1.25rem, 4vw, 2.5rem) var(--blog-gutter) 4rem;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(21rem, 100%), 1fr));
    gap: 1.5rem;
  }

  h2 {
    margin: 0 0 0.4rem;
    color: var(--halo-text-muted);
    font-size: 0.875rem;
    font-weight: 500;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    justify-content: space-between;
    gap: 1rem;
    padding: 0.45rem 0;
    border-bottom: 1px solid var(--halo-border);
    font-size: 0.9375rem;
  }

  li a {
    color: var(--halo-text-main);
  }
</style>
