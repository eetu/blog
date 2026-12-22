<script lang="ts">
  import { api, type Connection, messageOf } from "#lib/api.ts";
  import CopyLine from "#lib/components/CopyLine.svelte";
  import { formatDate } from "#lib/format.ts";
  import { session } from "#lib/session.svelte.ts";
  import { resolve } from "$app/paths";
  import { page } from "$app/state";

  let connections = $state<Connection[]>([]);
  let error = $state<string | null>(null);

  const address = $derived(`${page.url.origin}/mcp`);
  const clients = $derived([
    {
      name: "claude code",
      lines: [
        `claude mcp add --scope user --transport http captains-blog ${address}`,
        "claude mcp login captains-blog",
      ],
    },
    {
      name: "opencode",
      lines: [
        `opencode mcp add --global --url ${address} captains-blog`,
        "opencode mcp auth captains-blog",
      ],
    },
  ]);

  const load = () =>
    api.connections().then(
      (list) => (connections = list),
      (e) => (error = messageOf(e)),
    );

  $effect(() => {
    if (session.user) {
      void load();
    }
  });

  const disconnect = async (id: string) => {
    try {
      await api.disconnect(id);
      error = null;
      await load();
    } catch (e) {
      error = messageOf(e);
    }
  };
</script>

<svelte:head><title>write with an llm · captain's blog</title></svelte:head>

<div class="page">
  <h1>write with an llm</h1>
  <p>how to connect your coding agent to add and edit your posts.</p>

  {#each clients as client (client.name)}
    <section>
      <h2>{client.name}</h2>
      {#each client.lines as line (line)}
        <CopyLine text={line} />
      {/each}
    </section>
  {/each}
  <p class="quiet">
    the second command opens this blog in the browser. sign in there and press allow.
  </p>

  <section>
    <h2>another app</h2>
    <p>add this address as a remote mcp server with oauth.</p>
    <CopyLine text={address} />
  </section>

  <section>
    <h2>then ask</h2>
    <blockquote>
      draft a post on captain's blog from the notes in this folder, and upload the screenshots.
    </blockquote>
    <blockquote>shorten the second section of my draft about release workflows.</blockquote>
  </section>

  <section aria-labelledby="connected">
    <h2 id="connected">connected apps</h2>
    {#if error}
      <p class="error" role="alert">{error}</p>
    {/if}
    {#if session.known && !session.user}
      <p>
        <a href="{resolve("/sign-in")}?next={encodeURIComponent(page.url.pathname)}">sign in</a> to
        see yours.
      </p>
    {:else}
      <ul>
        {#each connections as connection (connection.id)}
          <li>
            <div>
              <strong>{connection.client_name}</strong>
              <span class="quiet">
                {connection.last_used_at
                  ? `last used ${formatDate(connection.last_used_at)}`
                  : "not used yet"}
                · until {formatDate(connection.expires_at)}
              </span>
            </div>
            <button
              type="button"
              class="btn"
              aria-label="disconnect {connection.client_name}"
              onclick={() => disconnect(connection.id)}
              >disconnect</button
            >
          </li>
        {:else}
          <li class="quiet">none yet.</li>
        {/each}
      </ul>
    {/if}
  </section>
</div>

<style>
  .page {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 1.5rem;
    max-width: var(--blog-measure);
    margin: 0 auto;
    padding: clamp(1.75rem, 5vw, 3rem) var(--blog-gutter) 5rem;
  }

  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 0.6rem;
  }

  h1,
  h2,
  p,
  blockquote {
    margin: 0;
  }

  h1 {
    font-size: 1.8rem;
  }

  h2 {
    margin-top: 0.75rem;
    font-size: 1.1rem;
  }

  a {
    color: var(--halo-accent-ink);
  }

  blockquote {
    padding-left: 1rem;
    border-left: 3px solid var(--halo-accent);
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    padding: 0.6rem 0;
    border-bottom: 1px solid var(--halo-border);
  }

  li div {
    display: grid;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  li .quiet {
    font-size: 0.875rem;
  }

  .error {
    color: var(--halo-danger);
  }
</style>
