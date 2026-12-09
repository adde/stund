<script lang="ts">
  import type { Snippet } from 'svelte'
  import Toolbar from './Toolbar.svelte'

  type Props = {
    title: string
    /** Toolbar actions. */
    actions?: Snippet
    /** Content that stays put above the scrolling area. */
    pinned?: Snippet
    /**
     * `false` gives the content the remaining height as a flex column instead
     * of a scrolling area, for a view that scrolls a part of itself.
     */
    scroll?: boolean
    children: Snippet
  }
  let { title, actions, pinned, scroll = true, children }: Props = $props()

  let scrolled = $state(false)
</script>

<!-- A view: toolbar, then content at most 880 px wide that scrolls on its own. -->
<section class="flex h-full min-w-0 flex-col" aria-label={title}>
  <Toolbar {title} scrolled={scrolled && !pinned}>
    {@render actions?.()}
  </Toolbar>
  {#if pinned}
    <div
      class={[
        'shrink-0 border-b transition-colors duration-[120ms]',
        scrolled ? 'border-hairline' : 'border-transparent',
      ]}
    >
      <div class="mx-auto w-full max-w-[928px] px-6">
        {@render pinned()}
      </div>
    </div>
  {/if}
  {#if scroll}
    <div
      class="min-h-0 flex-1 overflow-x-hidden overflow-y-auto"
      onscroll={(event) => (scrolled = event.currentTarget.scrollTop > 0)}
    >
      <div class="mx-auto w-full max-w-[928px] px-6 pb-8">
        {@render children()}
      </div>
    </div>
  {:else}
    <div class="mx-auto flex min-h-0 w-full max-w-[928px] flex-1 flex-col px-6 pb-5">
      {@render children()}
    </div>
  {/if}
</section>
