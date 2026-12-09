<script lang="ts">
  import Button from './Button.svelte'
  import Dialog from './Dialog.svelte'

  type Props = {
    open: boolean
    title: string
    /** One or two lines beneath the title. */
    message?: string
    confirmLabel: string
    /** Use for deletes: the confirm button is red. */
    danger?: boolean
    onconfirm: () => void
  }
  let { open = $bindable(), title, message, confirmLabel, danger = false, onconfirm }: Props =
    $props()

  function confirm() {
    open = false
    onconfirm()
  }
</script>

<Dialog bind:open {title} width={360}>
  {#if message}
    <p class="-mt-2 text-fg-muted">{message}</p>
  {/if}
  {#snippet footer()}
    <!-- The safe choice has the initial focus. -->
    <!-- svelte-ignore a11y_autofocus -->
    <Button autofocus onclick={() => (open = false)}>Cancel</Button>
    <Button variant={danger ? 'danger' : 'primary'} onclick={confirm}>{confirmLabel}</Button>
  {/snippet}
</Dialog>
