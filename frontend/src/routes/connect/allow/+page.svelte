<script lang="ts">
  import { type Asking, api, messageOf } from "#lib/api.ts";
  import { session } from "#lib/session.svelte.ts";
  import { goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { page } from "$app/state";

  let asking = $state<Asking>();
  let error = $state<string | null>(null);
  let answered = $state(false);

  const ask = $derived(new URLSearchParams(page.url.search));

  $effect(() => {
    if (session.known && !session.user) {
      const next = encodeURIComponent(page.url.pathname + page.url.search);
      // biome-ignore lint/nursery/useSvelteKitResolve: resolved, with a query added
      void goto(`${resolve("/sign-in")}?next=${next}`, { replaceState: true });
    } else if (session.user) {
      api.asking(ask).then(
        (who) => (asking = who),
        (e) => (error = messageOf(e)),
      );
    }
  });

  const answer = async (choice: "allow" | "refuse") => {
    answered = true;
    try {
      location.assign(await api.answer(ask, choice));
    } catch (e) {
      answered = false;
      error = messageOf(e);
    }
  };
</script>

<svelte:head><title>connect an app · captain's blog</title></svelte:head>

{#if error}
  <div class="halo-card">
    <h1>this didn't work</h1>
    <p role="alert">{error}.</p>
    <p>start again from the app that sent you here.</p>
  </div>
{:else if asking && session.user}
  <div class="halo-card">
    <h1>let {asking.name} edit your posts?</h1>
    <p>
      it will work as <strong>{session.user.name}</strong>: read what you can read, and write,
      change and publish your posts.
    </p>
    <p class="quiet">
      {asking.host
        ? `the answer goes to ${asking.host}.`
        : "the answer goes to an app on this computer."}
      allow it only if you just started this yourself. it lasts 30 days, or until you disconnect it.
    </p>
    <div class="actions">
      <button type="button" class="btn" disabled={answered} onclick={() => answer("refuse")}
        >don't allow</button
      >
      <button type="button" class="btn primary" disabled={answered} onclick={() => answer("allow")}
        >allow</button
      >
    </div>
  </div>
{/if}

<style>
  .halo-card {
    display: grid;
    gap: 1rem;
    max-width: 28rem;
    margin: clamp(2rem, 10vh, 6rem) auto;
  }

  h1,
  p {
    margin: 0;
  }

  h1 {
    font-size: 1.4rem;
    overflow-wrap: anywhere;
  }

  p {
    font-size: 0.9375rem;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.6rem;
  }
</style>
