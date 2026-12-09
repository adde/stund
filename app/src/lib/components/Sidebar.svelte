<script lang="ts">
  import { apiBanner } from '../api'
  import { app } from '../state/app.svelte'
  import { VIEWS } from '../views'
  import Icon from './Icon.svelte'
  import MiniTimer from './MiniTimer.svelte'
</script>

<aside class="flex w-[216px] shrink-0 flex-col border-r border-hairline bg-sidebar">
  <!-- Room for the window's traffic lights; also a handle to drag the window by. -->
  <div data-tauri-drag-region class="h-[52px] shrink-0"></div>

  <nav aria-label="Views" class="flex flex-col gap-0.5 px-2">
    {#each VIEWS as view (view.id)}
      {@const selected = app.view === view.id}
      <button
        type="button"
        aria-current={selected ? 'page' : undefined}
        onclick={() => (app.view = view.id)}
        class={[
          'flex h-[30px] items-center gap-2 rounded-control px-2 text-left',
          'transition-colors duration-[120ms] ease-out',
          selected ? 'bg-active text-fg' : 'text-fg-muted hover:bg-hover hover:text-fg',
        ]}
      >
        <Icon icon={view.icon} />
        {view.label}
      </button>
    {/each}
  </nav>

  <div data-tauri-drag-region class="min-h-4 flex-1"></div>

  <MiniTimer />

  {#if apiBanner}
    <p class="border-t border-hairline px-4 py-2 text-caption text-fg-muted">{apiBanner}</p>
  {/if}
</aside>
