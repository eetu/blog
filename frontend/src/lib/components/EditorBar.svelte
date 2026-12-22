<script lang="ts">
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import Ellipsis from "@lucide/svelte/icons/ellipsis";
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import Globe from "@lucide/svelte/icons/globe";
  import Lock from "@lucide/svelte/icons/lock";
  import PenLine from "@lucide/svelte/icons/pen-line";
  import Trash from "@lucide/svelte/icons/trash-2";

  import { resolve } from "$app/paths";

  import { AUDIENCES, type Audience } from "../audience.ts";
  import type { Editor } from "../editor.svelte.ts";
  import Popover from "./Popover.svelte";
  import ThemePicker from "./ThemePicker.svelte";

  type Props = {
    editor: Editor;
    onsave: () => void;
    onpublish: () => void;
    onaudience: (audience: Audience) => void;
    onresolve: () => void;
    ondelete: () => void;
  };

  let { editor, onsave, onpublish, onaudience, onresolve, ondelete }: Props = $props();

  const READERS: { audience: Audience; Icon: typeof Globe }[] = [
    { audience: "everyone", Icon: Globe },
    { audience: "members", Icon: Lock },
    { audience: "author", Icon: PenLine },
  ];
  const Now = $derived(editor.audience === "everyone" ? Globe : Lock);
  const trouble = $derived(editor.trouble);
  const saveFailed = $derived(
    trouble !== null && trouble.kind !== "other" && trouble.kind !== "untitled",
  );
  const status = $derived.by(() => {
    // A draft saves itself, so to its author typing and saving are one thing.
    if (editor.saving || (editor.dirty && !editor.published)) {
      return "saving";
    }
    if (editor.dirty) {
      return "not saved";
    }
    if (editor.updated) {
      return "updated";
    }
    return editor.empty ? "" : "saved";
  });

  const retry = () => {
    trouble?.retry?.();
    // The retry button goes away, and the focus with it.
    document.getElementById("main-action")?.focus();
  };
</script>

<div class="bar">
  <ThemePicker value={editor.theme} onpick={(id) => (editor.theme = id)} />
  <div class="actions">
    <!-- Both live regions stay in the page: one that appears with its text isn't read. -->
    <span class="told" role="status">{editor.told}</span>
    <span class="trouble" role="alert">
      {#if trouble}
        {trouble.text}
        {#if trouble.kind === "conflict"}
          <button type="button" class="link" onclick={onresolve}>resolve</button>
        {:else if trouble.retry}
          <button type="button" class="link" onclick={retry}>retry</button>
        {/if}
      {/if}
    </span>
    {#if !saveFailed}
      <span
        class="quiet status"
        title={editor.published ? undefined : "drafts save themselves · ⌘S saves now"}
        >{status}</span
      >
    {/if}

    {#if editor.published}
      <Popover id="readers" label="who can read this: {AUDIENCES[editor.audience].name}">
        {#snippet face()}
          <Now />{AUDIENCES[editor.audience].name}<ChevronDown />
        {/snippet}
        {#snippet children(close)}
          <span class="quiet">who can read this</span>
          {#each READERS as { audience, Icon } (audience)}
            <button
              type="button"
              class="btn bare item reader"
              aria-pressed={audience === editor.audience}
              onclick={() => {
                close();
                if (audience !== editor.audience) {
                  onaudience(audience);
                }
              }}
            >
              <Icon />
              <span
                >{AUDIENCES[audience].name}
                <small class="quiet">{AUDIENCES[audience].hint}</small></span
              >
            </button>
          {/each}
        {/snippet}
      </Popover>
    {:else}
      <span class="quiet draft"><PenLine />draft, only you</span>
    {/if}

    <Popover id="more" label="more" class="bare icon">
      {#snippet face()}
        <Ellipsis />
      {/snippet}
      {#snippet children(close)}
        {#if editor.published && editor.slug}
          <a
            class="btn bare item"
            href={resolve("/posts/[slug]", { slug: editor.slug })}
            target="_blank"
            rel="noopener"
            onclick={close}
            ><ExternalLink />open post</a
          >
        {:else}
          <button type="button" class="btn bare item" disabled
            ><ExternalLink />open post <small>not published yet</small></button
          >
        {/if}
        <button
          type="button"
          class="btn bare item danger"
          onclick={() => {
            close();
            ondelete();
          }}
          ><Trash />delete</button
        >
      {/snippet}
    </Popover>

    {#if editor.published}
      <!-- aria-disabled and not disabled: the button keeps the focus after a save. -->
      <button
        type="button"
        id="main-action"
        class="btn primary"
        title="⌘S · readers get it at once"
        aria-disabled={editor.saving || !editor.dirty}
        onclick={onsave}
        >save</button
      >
    {:else}
      <button type="button" id="main-action" class="btn primary" onclick={onpublish}
        >publish</button
      >
    {/if}
  </div>
</div>

<style>
  .bar,
  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem 0.75rem;
  }

  .bar {
    justify-content: space-between;
    padding: 0.6rem var(--blog-gutter);
    border-bottom: 1px solid var(--halo-border);
    background: var(--halo-bg-light);
  }

  .actions {
    gap: 0.5rem;
  }

  .status,
  .trouble {
    font-size: 0.8125rem;
  }

  .trouble {
    color: var(--halo-danger);
  }

  .trouble:empty {
    display: contents;
  }

  .link {
    padding: 0.4rem 0.2rem;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-decoration: underline;
    cursor: pointer;
  }

  .draft {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    min-height: 2.25rem;
    font-size: 0.875rem;
  }

  .draft > :global(svg) {
    width: 1.05rem;
    height: 1.05rem;
  }

  .reader {
    height: auto;
    padding-block: 0.45rem;
    text-align: left;
  }

  .reader[aria-pressed="true"] {
    background: var(--halo-accent-soft);
  }

  .reader span {
    display: grid;
    gap: 0.3rem;
  }

  small {
    font-size: 0.8125rem;
    font-weight: 400;
  }

  .told {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }

  @media (max-width: 800px) {
    .actions {
      width: 100%;
    }

    /* The status reads after the readers, and the last two keep to the right. */
    .status {
      order: 1;
    }

    .trouble:not(:empty) {
      width: 100%;
    }

    .actions > :global(button[popovertarget="more"]) {
      order: 2;
      margin-left: auto;
    }

    #main-action {
      order: 3;
    }
  }
</style>
