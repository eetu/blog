<script lang="ts">
  import { THEMES } from "../themes.ts";

  type Props = { value: string; onpick: (id: string) => void };

  let { value, onpick }: Props = $props();
</script>

<fieldset>
  <legend class="quiet">colours</legend>
  {#each THEMES as theme (theme.id)}
    <label title={theme.name}>
      <input
        type="radio"
        name="theme"
        value={theme.id}
        aria-label={theme.name}
        checked={theme.id === value}
        onchange={() => onpick(theme.id)}
      />
      <span class="chip">
        {#each theme.swatches as swatch (swatch)}
          <i style:background={swatch}></i>
        {/each}
      </span>
    </label>
  {/each}
  <span class="name">{THEMES.find((theme) => theme.id === value)?.name}</span>
</fieldset>

<style>
  fieldset {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
    font-size: 0.8125rem;
  }

  legend {
    float: left;
    padding: 0;
  }

  label {
    cursor: pointer;
  }

  input {
    position: absolute;
    opacity: 0;
  }

  .chip {
    display: flex;
    width: 2.9rem;
    height: 1.6rem;
    overflow: hidden;
    border: 2px solid var(--halo-bg-main);
    border-radius: var(--halo-radius-pill);
    outline: 1px solid var(--halo-border);
  }

  .chip i {
    flex: 1;
  }

  input:checked + .chip {
    outline: 2px solid var(--halo-accent-ink);
  }

  input:focus-visible + .chip {
    outline: 3px solid var(--halo-info);
  }

  @media (max-width: 560px) {
    fieldset {
      justify-content: space-between;
      width: 100%;
    }

    .chip {
      width: 2.7rem;
    }

    legend {
      position: absolute;
      clip-path: inset(50%);
    }

    .name {
      display: none;
    }
  }
</style>
