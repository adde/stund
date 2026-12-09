<script lang="ts">
  type Props = {
    label: string
    checked: boolean
    onchange?: (checked: boolean) => void
  }
  let { label, checked = $bindable(), onchange }: Props = $props()

  function toggle() {
    checked = !checked
    onchange?.(checked)
  }
</script>

<!-- A small switch with its label; the whole thing is one control. -->
<button
  type="button"
  role="switch"
  aria-checked={checked}
  onclick={toggle}
  class="flex h-7 shrink-0 items-center gap-2 rounded-control px-1.5 text-fg-muted transition-colors duration-[120ms] hover:text-fg"
>
  {label}
  <span
    aria-hidden="true"
    class={[
      'flex h-4 w-7 items-center rounded-full border p-px transition-colors duration-[120ms] ease-out',
      checked ? 'border-accent-fill bg-accent-fill' : 'border-strong bg-subtle',
    ]}
  >
    <span
      class={[
        'size-3 rounded-full transition-transform duration-[120ms] ease-out',
        checked ? 'translate-x-3 bg-on-accent' : 'bg-fg-muted',
      ]}
    ></span>
  </span>
</button>
