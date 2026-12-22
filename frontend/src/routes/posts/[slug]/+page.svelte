<script lang="ts">
  import PenLine from "@lucide/svelte/icons/pen-line";
  import { tick } from "svelte";
  import { ApiError, api, messageOf, type ReadPost } from "#lib/api.ts";
  import Byline from "#lib/components/Byline.svelte";
  import PostView from "#lib/components/PostView.svelte";
  import { session } from "#lib/session.svelte.ts";
  import { resolve } from "$app/paths";
  import { page } from "$app/state";

  let post = $state<ReadPost>();
  let error = $state<string | null>(null);
  let hidden = $state(false);

  const load = async (slug: string, isStale: () => boolean) => {
    try {
      const loaded = await api.read(slug);
      if (isStale()) {
        return;
      }
      post = loaded;
      await tick();
      // The text arrives after the browser has already looked for the #anchor.
      if (location.hash) {
        document.getElementById(decodeURIComponent(location.hash.slice(1)))?.scrollIntoView();
      }
    } catch (e) {
      if (!isStale()) {
        hidden = e instanceof ApiError && e.status === 404;
        error = messageOf(e);
      }
    }
  };

  $effect(() => {
    let stale = false;
    post = undefined;
    error = null;
    void load(page.params.slug ?? "", () => stale);
    return () => {
      stale = true;
    };
  });

  /** Coming back to the page shows what changed meanwhile. */
  const refresh = async () => {
    const shown = post;
    if (!shown?.slug || document.visibilityState !== "visible") {
      return;
    }
    const now = await api.read(shown.slug).catch(() => shown);
    if (post === shown && now.updated_at !== shown.updated_at) {
      post = now;
    }
  };

  // On <html>, so the header and the space around the article take the colours too.
  $effect(() => {
    if (post) {
      document.documentElement.dataset.postTheme = post.theme;
    }
    return () => delete document.documentElement.dataset.postTheme;
  });
</script>

<svelte:window onfocus={refresh} />
<svelte:document onvisibilitychange={refresh} />

<svelte:head
  ><title>{post ? `${post.title} · captain's blog` : "captain's blog"}</title></svelte:head
>

{#snippet article(shown: ReadPost)}
  <PostView title={shown.title} theme={shown.theme} html={shown.html}>
    {#snippet byline()}
      <div class="byline">
        <Byline post={shown} />
        {#if shown.mine}
          <a class="btn" href={resolve("/edit/[id]", { id: shown.id })}><PenLine />edit</a>
        {/if}
      </div>
    {/snippet}
  </PostView>
{/snippet}

{#if post}
  {@render article(post)}
{:else if hidden && session.known && !session.user}
  <div class="note">
    <p>there is no public post here. it may be for members only.</p>
    <a class="btn" href="{resolve("/sign-in")}?next={encodeURIComponent(page.url.pathname)}"
      >sign in</a
    >
  </div>
{:else if hidden}
  <div class="note"><p>no post at this address.</p></div>
{:else if error}
  <div class="note"><p role="alert">{error}</p></div>
{/if}

<style>
  .byline {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    min-height: 2.25rem;
  }

  /* On the title band, whose colours are the theme's own. */
  .byline .btn {
    border-color: currentColor;
    background: transparent;
    color: inherit;
  }

  .note {
    max-width: var(--blog-measure);
    margin: 4rem auto;
    padding: 0 var(--blog-gutter);
  }
</style>
