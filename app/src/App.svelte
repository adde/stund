<script lang="ts">
  import { onMount } from 'svelte'
  import Sidebar from './lib/components/Sidebar.svelte'
  import Toasts from './lib/components/Toasts.svelte'
  import { app, start } from './lib/state/app.svelte'
  import { VIEWS } from './lib/views'
  import Activities from './lib/views/Activities.svelte'
  import Export from './lib/views/Export.svelte'
  import Projects from './lib/views/Projects.svelte'
  import Timer from './lib/views/Timer.svelte'

  onMount(() => start())

  // Cmd+1 … Cmd+4 switch views (Ctrl on Linux).
  function onKeyDown(event: KeyboardEvent) {
    if (!(event.metaKey || event.ctrlKey) || event.altKey || event.shiftKey) return
    const view = VIEWS[Number(event.key) - 1]
    if (!view) return
    event.preventDefault()
    app.view = view.id
  }

  // The webview's own context menu (Reload, Inspect…) has no place in the
  // app. Text fields keep theirs, for cut, copy and paste.
  function onContextMenu(event: MouseEvent) {
    const target = event.target
    if (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement) return
    event.preventDefault()
  }
</script>

<svelte:window onkeydown={onKeyDown} oncontextmenu={onContextMenu} />

<div class="flex h-full">
  <Sidebar />
  <main class="min-w-0 flex-1 bg-bg">
    {#if app.view === 'timer'}
      <Timer />
    {:else if app.view === 'projects'}
      <Projects />
    {:else if app.view === 'activities'}
      <Activities />
    {:else}
      <Export />
    {/if}
  </main>
</div>

<Toasts />
