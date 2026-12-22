<script lang="ts">
  type Props = {
    swatches: string[];
    /** Picks one of the arrangements, the same one for the same seed. */
    seed: string;
  };

  let { swatches, seed }: Props = $props();

  const ARRANGEMENTS = ["side", "top", "columns"] as const;
  const arrangement = $derived(
    ARRANGEMENTS[[...seed].reduce((sum, c) => sum + c.charCodeAt(0), 0) % ARRANGEMENTS.length],
  );
</script>

<!-- The colours laid out the way the plates of the colour book are: one block leads. -->
<div class="plate {arrangement}" aria-hidden="true">
  <span class="lead" style:background={swatches[0]}></span>
  <div class="rest">
    {#each swatches.slice(1) as swatch, i (swatch)}
      <span style:background={swatch} style:flex-grow={swatches.length - i}></span>
    {/each}
  </div>
</div>

<style>
  .plate,
  .rest {
    display: flex;
    min-height: 0;
  }

  .plate {
    width: 100%;
    height: 100%;
  }

  .lead {
    flex: 3;
  }

  .rest {
    flex: 2;
  }

  .rest span {
    flex: 1;
  }

  .side .rest,
  .top {
    flex-direction: column;
  }
</style>
