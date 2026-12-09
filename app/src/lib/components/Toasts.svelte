<script lang="ts">
  import CircleAlert from '@lucide/svelte/icons/circle-exclamation-point'
  import X from '@lucide/svelte/icons/x'
  import { app, dismissToast } from '../state/app.svelte'
  import Button from './Button.svelte'
  import Icon from './Icon.svelte'
  import IconButton from './IconButton.svelte'
</script>

<div
  aria-live="polite"
  class="pointer-events-none fixed inset-x-0 bottom-5 z-50 flex flex-col items-center gap-2 px-6"
>
  {#each app.toasts as toast (toast.id)}
    <div
      class="pointer-events-auto flex min-h-9 max-w-[480px] animate-appear items-center gap-2 rounded-card bg-surface py-1.5 pr-2 pl-3 text-fg shadow-popover"
    >
      {#if toast.kind === 'error'}
        <Icon icon={CircleAlert} class="text-danger" label="Error" />
      {/if}
      <span class="py-0.5 pr-1">{toast.message}</span>
      {#if toast.action}
        {@const action = toast.action}
        <Button
          variant="ghost"
          size="compact"
          class="!text-accent-text"
          onclick={() => {
            dismissToast(toast.id)
            action.run()
          }}
        >
          {action.label}
        </Button>
      {/if}
      {#if toast.kind === 'error'}
        <IconButton icon={X} label="Dismiss" size="compact" onclick={() => dismissToast(toast.id)} />
      {/if}
    </div>
  {/each}
</div>
