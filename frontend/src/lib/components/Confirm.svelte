<script lang="ts">
  import type { Snippet } from "svelte";

  export type Choice = { verb: string; danger?: boolean; act: () => Promise<void> | void };

  type Props = {
    title: string;
    text?: string;
    /** A second line, about edits that aren't saved. */
    note?: string | false;
    choices: Choice[];
    children?: Snippet;
    oncancel: () => void;
  };

  let { title, text, note = false, choices, children, oncancel }: Props = $props();

  const last = $derived(choices.length - 1);
  let busy = $state(false);
  let dialog: HTMLDialogElement;

  const open = (element: HTMLDialogElement) => {
    dialog = element;
    const opener = document.activeElement;
    element.showModal();
    return () => {
      if (opener instanceof HTMLElement && opener.isConnected) {
        opener.focus();
      }
    };
  };

  const choose = async ({ act }: Choice) => {
    busy = true;
    try {
      await act();
    } finally {
      busy = false;
    }
  };

  const onsubmit = (event: SubmitEvent) => {
    event.preventDefault();
    void choose(choices[last]);
  };
</script>

<dialog
  class="halo-card"
  aria-labelledby="confirm-title"
  {@attach open}
  oncancel={(event) => busy && event.preventDefault()}
  onclose={oncancel}
>
  <form {onsubmit}>
    <h2 id="confirm-title">{title}</h2>
    {#if text}
      <p>{text}</p>
    {/if}
    {@render children?.()}
    {#if note}
      <p>{note}</p>
    {/if}
    <div class="actions">
      <button type="button" class="btn" disabled={busy} onclick={() => dialog.close()}
        >cancel</button
      >
      {#each choices as choice, i (choice.verb)}
        <button
          type={i === last ? "submit" : "button"}
          class={["btn", { danger: choice.danger, primary: i === last && !choice.danger }]}
          disabled={busy}
          onclick={i === last ? undefined : () => choose(choice)}
          >{choice.verb}</button
        >
      {/each}
    </div>
  </form>
</dialog>

<style>
  dialog {
    width: min(27rem, calc(100vw - 2rem));
    border: 0;
    color: var(--halo-text-main);
  }

  dialog::backdrop {
    background: rgb(0 0 0 / 35%);
  }

  form {
    display: grid;
    gap: 0.75rem;
  }

  h2,
  p {
    margin: 0;
  }

  h2 {
    font-size: 1.15rem;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 0.5rem;
    margin-top: 0.5rem;
  }
</style>
