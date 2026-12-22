<script lang="ts">
  import PenLine from "@lucide/svelte/icons/pen-line";

  import { goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { page } from "$app/state";

  import { api, messageOf } from "../api.ts";
  import { session } from "../session.svelte.ts";
  import ProfileMenu from "./ProfileMenu.svelte";
  import Wordmark from "./Wordmark.svelte";

  let error = $state<string | null>(null);

  const write = async () => {
    try {
      const draft = await api.create();
      error = null;
      await goto(resolve("/edit/[id]", { id: draft.id }));
    } catch (e) {
      error = messageOf(e);
    }
  };
</script>

<header>
  <a class="home" href={resolve("/")} aria-label="blog, front page"><Wordmark /></a>
  <nav>
    {#if error}
      <span class="error" role="alert">{error}</span>
    {/if}
    {#if session.user}
      {#if page.route.id !== "/edit/[id]"}
        <button type="button" class="btn primary" onclick={write}><PenLine />write</button>
      {/if}
    {:else if session.known && page.route.id !== "/sign-in"}
      <a class="btn" href="{resolve("/sign-in")}?next={encodeURIComponent(page.url.pathname)}"
        >sign in</a
      >
    {/if}
    <ProfileMenu />
  </nav>
</header>

<style>
  header {
    position: sticky;
    top: 0;
    z-index: 2;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    padding: calc(0.6rem + env(safe-area-inset-top)) var(--blog-gutter) 0.6rem;
    border-bottom: 1px solid var(--halo-border);
    background: var(--halo-body);
  }

  .home {
    color: inherit;
    text-decoration: none;
  }

  nav {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    min-height: 2.25rem;
  }

  .error {
    color: var(--halo-danger);
    font-size: 0.875rem;
  }
</style>
