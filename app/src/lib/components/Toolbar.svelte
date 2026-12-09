<script lang="ts">
  import type { Snippet } from 'svelte'

  type Props = {
    title: string
    /** Draws the hairline that appears once the content beneath has scrolled. */
    scrolled?: boolean
    /** Actions on the right. */
    children?: Snippet
  }
  let { title, scrolled = false, children }: Props = $props()
</script>

<!-- The empty parts of the bar drag the window; the controls stay clickable. -->
<header
  data-tauri-drag-region
  class={[
    'flex h-[52px] shrink-0 items-center gap-3 border-b px-6 transition-colors duration-[120ms]',
    scrolled ? 'border-hairline' : 'border-transparent',
  ]}
>
  <h1 data-tauri-drag-region class="text-title font-semibold">{title}</h1>
  <div data-tauri-drag-region class="h-full flex-1"></div>
  {@render children?.()}
</header>
