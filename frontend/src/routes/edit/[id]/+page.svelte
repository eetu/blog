<script lang="ts">
  import { tick, untrack } from "svelte";
  import { ApiError, api, messageOf } from "#lib/api.ts";
  import { AUDIENCES, type Audience } from "#lib/audience.ts";
  import Confirm from "#lib/components/Confirm.svelte";
  import EditorBar from "#lib/components/EditorBar.svelte";
  import MarkdownPane from "#lib/components/MarkdownPane.svelte";
  import PreviewPane from "#lib/components/PreviewPane.svelte";
  import { Editor } from "#lib/editor.svelte.ts";
  import { beforeNavigate, goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { page } from "$app/state";

  const AUTOSAVE_MS = 1000;
  const RETRY_MS = 10_000;
  const FOLLOW_MS = 3000;

  type Question = Audience | "publish" | "delete" | "resolve" | "leave";

  let editor = $state<Editor>();
  let error = $state<string | null>(null);
  let showing = $state<"text" | "preview">("text");
  let asking = $state<Question | null>(null);
  let publishTo = $state<"members" | "everyone">("members");
  let leavingTo = "";

  $effect(() => {
    const id = page.params.id ?? "";
    let stale = false;
    editor = undefined;
    error = null;
    api.source(id).then(
      (source) => {
        if (!stale) {
          editor = new Editor(source);
        }
      },
      (e) => {
        if (!stale) {
          const notTheirs = e instanceof ApiError && (e.status === 404 || e.status === 401);
          error = notTheirs ? "no post of yours at this address." : messageOf(e);
        }
      },
    );
    return () => {
      stale = true;
    };
  });

  // Drafts save themselves. A published post changes only when its author says so.
  $effect(() => {
    const kind = editor?.trouble?.kind;
    if (!editor?.dirty || editor.published || kind === "conflict" || kind === "signed-out") {
      return;
    }
    // Read so that every keystroke restarts the wait.
    void [editor.title, editor.body, editor.theme];
    const { save } = editor;
    const timer = setTimeout(() => untrack(() => save()), AUTOSAVE_MS);
    return () => clearTimeout(timer);
  });

  $effect(() => {
    if (editor?.trouble?.kind !== "unsaved" || editor.published) {
      return;
    }
    const { save } = editor;
    const timer = setTimeout(() => untrack(() => save()), RETRY_MS);
    return () => clearTimeout(timer);
  });

  const done = () => {
    asking = null;
  };

  /** Empties the live region first: the same words twice are otherwise read once. */
  const tell = async (text: string) => {
    if (editor) {
      editor.told = "";
      await tick();
      editor.told = text;
    }
  };

  // An agent or another tab may save this post while it is open here.
  const follow = async () => {
    if (document.visibilityState === "visible" && asking === null && (await editor?.follow())) {
      await tell("updated with a change made elsewhere");
    }
  };

  $effect(() => {
    const timer = setInterval(follow, FOLLOW_MS);
    return () => clearInterval(timer);
  });

  const save = async () => {
    if (editor?.dirty && (await editor.save())) {
      await tell("saved");
    }
  };

  const askToPublish = async () => {
    if (!editor) {
      return;
    }
    if (editor.title.trim() === "") {
      editor.trouble = { kind: "untitled", text: "give it a title first" };
      showing = "text";
      await tick();
      document.getElementById("post-title")?.focus();
      return;
    }
    publishTo = "members";
    asking = "publish";
  };

  const publish = async () => {
    const first = editor?.slug === null;
    if ((await editor?.save()) && (await editor?.setAudience(publishTo)) && first && editor?.slug) {
      await goto(resolve("/posts/[slug]", { slug: editor.slug }));
    }
    done();
  };

  const change = async (audience: Audience) => {
    await editor?.setAudience(audience);
    done();
    await tick();
    if (audience === "author") {
      // The button that opened the question went away with the audience.
      document.getElementById("main-action")?.focus();
    }
  };

  const settle = async (keep: "theirs" | "mine") => {
    if (await editor?.resolve(keep)) {
      await tell(keep === "mine" ? "saved" : "the other version is loaded");
    }
    done();
  };

  const discard = async () => {
    const doomed = editor;
    if (!doomed) {
      return;
    }
    try {
      await api.remove(doomed.id);
      editor = undefined;
      done();
      await goto(resolve("/"));
    } catch (e) {
      doomed.trouble = { kind: "other", text: `not deleted: ${messageOf(e)}`, retry: discard };
      done();
    }
  };

  const go = async () => {
    // biome-ignore lint/nursery/useSvelteKitResolve: the address the author was already going to
    await goto(leavingTo);
  };

  beforeNavigate(async ({ cancel, to, willUnload }) => {
    if (!editor?.dirty) {
      return;
    }
    cancel();
    if (willUnload || !to) {
      return;
    }
    leavingTo = to.url.pathname + to.url.search + to.url.hash;
    if (!editor.published && (await editor.save())) {
      await go();
    } else {
      asking = "leave";
    }
  });

  const leave = async () => {
    editor = undefined;
    done();
    await go();
  };

  const onkeydown = (event: KeyboardEvent) => {
    if ((event.metaKey || event.ctrlKey) && event.key === "s") {
      event.preventDefault();
      if (asking === null) {
        void save();
      }
    }
  };
</script>

<svelte:document onvisibilitychange={follow} />
<svelte:window {onkeydown} />
<svelte:head><title>{editor?.title || "untitled"} · editing</title></svelte:head>

{#if editor}
  <div class="editor">
    <EditorBar
      {editor}
      onsave={save}
      onpublish={askToPublish}
      onaudience={(audience) => (asking = audience)}
      onresolve={() => (asking = "resolve")}
      ondelete={() => (asking = "delete")}
    />
    <div class="tabs" role="group" aria-label="view">
      {#each ["text", "preview"] as const as tab (tab)}
        <button
          type="button"
          class="btn bare"
          aria-pressed={showing === tab}
          onclick={() => (showing = tab)}
        >
          {tab}
        </button>
      {/each}
    </div>
    <div class="panes" data-showing={showing}>
      <MarkdownPane {editor} />
      <PreviewPane {editor} />
    </div>
  </div>
{:else if error}
  <p class="note" role="alert">{error}</p>
{/if}

{#if asking === "publish"}
  <Confirm
    title="publish this post?"
    note={editor?.slug === null && "its link is made from the title and never changes."}
    choices={[{ verb: "publish", act: publish }]}
    oncancel={done}
  >
    <fieldset>
      <legend class="quiet">who can read it</legend>
      {#each ["members", "everyone"] as const as audience (audience)}
        <label>
          <input type="radio" name="audience" value={audience} bind:group={publishTo} />
          <span
            >{AUDIENCES[audience].name}
            <small class="quiet">{AUDIENCES[audience].hint}</small></span
          >
        </label>
      {/each}
    </fieldset>
  </Confirm>
{:else if asking === "everyone"}
  <Confirm
    title="make this post public?"
    text="anyone can read it without signing in."
    note={editor?.dirty && "your unsaved changes stay here; readers get the last saved version."}
    choices={[{ verb: "make public", act: () => change("everyone") }]}
    oncancel={done}
  />
{:else if asking === "members"}
  <Confirm
    title="make this post members only?"
    text="its link stops working for anyone not signed in."
    choices={[{ verb: "make members only", act: () => change("members") }]}
    oncancel={done}
  />
{:else if asking === "author"}
  <Confirm
    title="turn this post back into a draft?"
    text="only you can read it, and its link stops working. publishing again gives it a new date."
    note={editor?.dirty && "your unsaved changes are kept in the draft."}
    choices={[{ verb: "unpublish", danger: true, act: () => change("author") }]}
    oncancel={done}
  />
{:else if asking === "delete"}
  <Confirm
    title={editor?.published ? "delete this post?" : "delete this draft?"}
    text={editor?.published
      ? 'the text, its images and its link go for good. to only hide it, choose "only you" instead.'
      : "the text and its images go for good."}
    choices={[{ verb: "delete", danger: true, act: discard }]}
    oncancel={done}
  />
{:else if asking === "resolve"}
  <Confirm
    title="this post changed elsewhere"
    text="another tab or a connected app saved it after you opened it. replacing drops that version; loading it drops your changes here."
    choices={[
      { verb: "load it", act: () => settle("theirs") },
      { verb: "replace it", danger: true, act: () => settle("mine") },
    ]}
    oncancel={done}
  />
{:else if asking === "leave"}
  <Confirm
    title="leave without saving?"
    text={editor?.published
      ? "readers keep the last saved version. the changes here are lost."
      : "this draft can't be saved right now. what changed since the last save is lost."}
    choices={[{ verb: "leave", danger: true, act: leave }]}
    oncancel={done}
  />
{/if}

<style>
  .editor {
    display: flex;
    flex-direction: column;
    height: calc(100dvh - 3.5rem - env(safe-area-inset-top));
  }

  .panes {
    display: grid;
    flex: 1;
    grid-template-columns: 1fr 1fr;
    min-height: 0;
  }

  .panes > :global(* + *) {
    border-left: 1px solid var(--halo-border);
  }

  .tabs {
    display: none;
  }

  fieldset {
    display: grid;
    gap: 0.6rem;
    margin: 0;
    padding: 0;
    border: 0;
  }

  legend {
    margin-bottom: 0.5rem;
    padding: 0;
    font-size: 0.875rem;
  }

  label {
    display: flex;
    align-items: baseline;
    gap: 0.6rem;
    cursor: pointer;
  }

  label input {
    accent-color: var(--halo-accent);
  }

  label span {
    display: grid;
    gap: 0.15rem;
  }

  .note {
    max-width: var(--blog-measure);
    margin: 4rem auto;
    padding: 0 var(--blog-gutter);
  }

  @media (max-width: 800px) {
    .tabs {
      display: flex;
      border-bottom: 1px solid var(--halo-border);
    }

    .tabs [aria-pressed="true"] {
      color: var(--halo-accent-ink);
    }

    .panes {
      grid-template-columns: 1fr;
    }

    .panes[data-showing="text"] > :global(:last-child),
    .panes[data-showing="preview"] > :global(:first-child) {
      display: none;
    }

    .panes > :global(* + *) {
      border-left: 0;
    }
  }
</style>
