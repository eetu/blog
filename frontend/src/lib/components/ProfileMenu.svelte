<script lang="ts">
  import Cable from "@lucide/svelte/icons/cable";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import LogOut from "@lucide/svelte/icons/log-out";
  import Settings from "@lucide/svelte/icons/settings";

  import { resolve } from "$app/paths";

  import { messageOf } from "../api.ts";
  import { session } from "../session.svelte.ts";
  import ModePicker from "./ModePicker.svelte";
  import Popover from "./Popover.svelte";

  let error = $state<string | null>(null);

  const signOut = async () => {
    try {
      await session.signOut();
      location.assign(resolve("/"));
    } catch (e) {
      error = messageOf(e);
    }
  };
</script>

<Popover
  id="profile-menu"
  label={session.user ? `profile: ${session.user.name}` : "settings"}
  class={["bare", session.user ? "who" : "icon"]}
>
  {#snippet face()}
    {#if session.user}
      <span class="initial" aria-hidden="true">{[...session.user.name][0]}</span>
      <span class="name">{session.user.name}</span>
      <ChevronDown />
    {:else}
      <Settings />
    {/if}
  {/snippet}
  {#snippet children(close)}
    {#if session.user}
      <strong>{session.user.name}</strong>
    {/if}
    <span class="quiet">theme</span>
    <ModePicker />
    {#if session.user}
      <hr />
      <a class="btn bare item" href={resolve("/connect")} onclick={close}
        ><Cable />write with an llm</a
      >
      <button type="button" class="btn bare item" onclick={signOut}><LogOut />sign out</button>
    {/if}
    {#if error}
      <span class="error" role="alert">{error}</span>
    {/if}
  {/snippet}
</Popover>

<style>
  .initial {
    display: grid;
    place-items: center;
    width: 1.6rem;
    height: 1.6rem;
    border-radius: 50%;
    background: var(--halo-accent-soft);
    font-weight: 600;
    text-transform: uppercase;
  }

  strong {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .error {
    color: var(--halo-danger);
  }

  @media (max-width: 560px) {
    .name {
      display: none;
    }
  }
</style>
