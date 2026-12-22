<script lang="ts">
  import "#lib/styles/halo.css";
  import "@fontsource-variable/inter";
  import "@fontsource-variable/space-grotesk";
  import "#lib/styles/app.css";
  import "#lib/styles/themes.css";
  import "#lib/styles/prose.css";

  import { onMount } from "svelte";
  import AppHeader from "#lib/components/AppHeader.svelte";
  import { mode } from "#lib/mode.svelte.ts";
  import { session } from "#lib/session.svelte.ts";
  import { beforeNavigate } from "$app/navigation";
  import { updated } from "$app/state";

  import type { LayoutProps } from "./$types";

  let { children }: LayoutProps = $props();

  onMount(session.load);

  $effect(() => {
    if (mode.current === "auto") {
      delete document.documentElement.dataset.theme;
    } else {
      document.documentElement.dataset.theme = mode.current;
    }
  });

  // After a deploy the next link loads the new build, which never interrupts writing.
  beforeNavigate(({ willUnload, to }) => {
    if (updated.current && !willUnload && to?.url) {
      location.href = to.url.href;
    }
  });
</script>

<AppHeader />
<main>{@render children()}</main>
