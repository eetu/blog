<script lang="ts">
  import { messageOf } from "#lib/api.ts";
  import { session } from "#lib/session.svelte.ts";
  import { goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { page } from "$app/state";

  let name = $state("");
  let error = $state<string | null>(null);

  /** Only a path on this site: `//host` would leave it. */
  const next = $derived.by(() => {
    const wanted = page.url.searchParams.get("next") ?? "";
    return /^\/(?![/\\])/.test(wanted) ? wanted : resolve("/");
  });

  const failed = $derived(page.url.searchParams.has("failed"));
  const start = $derived(`/auth/start?next=${encodeURIComponent(next)}`);

  // With a provider the form is on its side: straight there, unless it just failed.
  $effect(() => {
    if (session.known && !session.anyName && !failed) {
      location.replace(start);
    }
  });

  const onsubmit = async (event: SubmitEvent) => {
    event.preventDefault();
    try {
      await session.signIn(name);
      // biome-ignore lint/nursery/useSvelteKitResolve: a path taken from the address bar
      await goto(next);
    } catch (e) {
      error = messageOf(e);
    }
  };
</script>

<svelte:head><title>sign in · captain's blog</title></svelte:head>

{#if failed}
  <div class="halo-card">
    <h1>signing in didn't work</h1>
    <a class="btn primary" href={start} data-sveltekit-reload>try again</a>
  </div>
{:else if session.anyName}
  <form class="halo-card" {onsubmit}>
    <h1>sign in</h1>
    <p class="quiet">local version: any name works.</p>
    <label>
      name
      <!-- svelte-ignore a11y_autofocus -- the page has nothing else to do -->
      <input class="field" bind:value={name} required maxlength="80" autocomplete="off" autofocus />
    </label>
    {#if error}
      <p class="error" role="alert">{error}</p>
    {/if}
    <button class="btn primary">sign in</button>
  </form>
{/if}

<style>
  form,
  div {
    display: grid;
    gap: 1rem;
    max-width: 24rem;
    margin: clamp(2rem, 10vh, 6rem) auto;
  }

  h1,
  p {
    margin: 0;
  }

  h1 {
    font-size: 1.4rem;
  }

  p,
  label {
    font-size: 0.9375rem;
  }

  label {
    display: grid;
    gap: 0.35rem;
  }

  .error {
    color: var(--halo-danger);
  }

  .btn {
    justify-content: center;
  }
</style>
