<script lang="ts">
  import ImagePlus from "@lucide/svelte/icons/image-plus";
  import { tick } from "svelte";

  import { movedCaret } from "../caret.ts";
  import type { Editor } from "../editor.svelte.ts";

  type Props = { editor: Editor };

  let { editor }: Props = $props();

  let textarea = $state<HTMLTextAreaElement>();
  let picker = $state<HTMLInputElement>();
  let dragging = $state(false);

  // Text that wasn't typed here would otherwise send the caret to the end.
  $effect.pre(() => {
    const after = editor.body;
    const area = textarea;
    if (!area || area.value === after) {
      return;
    }
    const { scrollTop, value: before } = area;
    const start = movedCaret(before, after, area.selectionStart);
    const end = movedCaret(before, after, area.selectionEnd);
    void tick().then(() => {
      area.setSelectionRange(start, end);
      area.scrollTop = scrollTop;
    });
  });

  const insert = (text: string) => {
    if (!textarea) {
      return;
    }
    textarea.focus();
    // Deprecated, but the only insertion that ⌘Z takes back.
    if (!document.execCommand("insertText", false, text)) {
      textarea.setRangeText(text, textarea.selectionStart, textarea.selectionEnd, "end");
      editor.body = textarea.value;
    }
  };

  const add = (files: FileList | null | undefined) => editor.addFiles([...(files ?? [])], insert);

  const onpaste = (event: ClipboardEvent) => {
    if (event.clipboardData?.files.length) {
      event.preventDefault();
      void add(event.clipboardData.files);
    }
  };

  const ondrop = (event: DragEvent) => {
    dragging = false;
    if (event.dataTransfer?.files.length) {
      event.preventDefault();
      void add(event.dataTransfer.files);
    }
  };

  const ondragover = (event: DragEvent) => {
    if (event.dataTransfer?.types.includes("Files")) {
      event.preventDefault();
      dragging = true;
    }
  };
</script>

<section
  aria-label="text"
  class={{ dragging }}
  {ondrop}
  {ondragover}
  ondragleave={() => (dragging = false)}
>
  <input
    id="post-title"
    class="title"
    placeholder="title"
    aria-label="title"
    maxlength="200"
    bind:value={editor.title}
  />
  <textarea
    bind:this={textarea}
    bind:value={editor.body}
    {onpaste}
    aria-label="post in markdown"
    placeholder="write in markdown, or drop a .md file and its images here"
    spellcheck="true"
  ></textarea>
  <footer>
    <button type="button" class="btn" onclick={() => picker?.click()}>
      <ImagePlus />add files
    </button>
    <input
      bind:this={picker}
      type="file"
      multiple
      hidden
      accept=".md,.markdown,image/png,image/jpeg,image/gif,image/webp"
      onchange={async (event) => {
        await add(event.currentTarget.files);
        event.currentTarget.value = "";
      }}
    />
    {#if editor.uploading > 0}
      <span class="quiet">uploading {editor.uploading}</span>
    {:else if editor.missing.length > 0}
      <span class="missing" role="status">not uploaded yet: {editor.missing.join(", ")}</span>
    {:else}
      <span class="quiet">paste or drop images straight into the text</span>
    {/if}
  </footer>
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    background: var(--halo-bg-main);
  }

  .dragging {
    outline: 2px dashed var(--halo-accent);
    outline-offset: -6px;
  }

  .title,
  textarea {
    border: 0;
    background: none;
    color: inherit;
    outline-offset: -2px;
  }

  .title {
    padding: 1.1rem 1.25rem 0.5rem;
    font: 600 1.4rem / 1.3 var(--halo-font-heading);
  }

  textarea {
    flex: 1;
    min-height: 12rem;
    padding: 0.5rem 1.25rem 1.25rem;
    resize: none;
    font:
      0.9375rem / 1.65 ui-monospace,
      "SF Mono",
      Menlo,
      Consolas,
      monospace;
  }

  ::placeholder {
    color: var(--halo-text-muted);
    opacity: 1;
  }

  footer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem 0.75rem;
    padding: 0.6rem 1.25rem calc(0.6rem + env(safe-area-inset-bottom));
    border-top: 1px solid var(--halo-border);
    font-size: 0.8125rem;
  }

  .missing {
    color: var(--halo-warning);
  }
</style>
