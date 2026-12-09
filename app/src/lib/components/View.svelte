<script lang="ts">
  import type { Snippet } from 'svelte'
  import Toolbar from './Toolbar.svelte'

  type Props = {
    title: string
    /** Toolbar actions. */
    actions?: Snippet
    /** Content that stays put above the scrolling area. */
    pinned?: Snippet
    children: Snippet
  }
  let { title, actions, pinned, children }: Props = $props()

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
  <div
    class="min-h-0 flex-1 overflow-x-hidden overflow-y-auto"
    onscroll={(event) => (scrolled = event.currentTarget.scrollTop > 0)}
  >
    <div class="mx-auto w-full max-w-[928px] px-6 pb-8">
      {@render children()}
    </div>
  </div>
</section>
