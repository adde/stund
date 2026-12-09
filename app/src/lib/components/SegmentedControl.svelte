<script lang="ts" generics="T extends string">
  type Props = {
    /** Accessible name of the group. */
    label: string
    options: ReadonlyArray<{ value: T; label: string }>
    value: T
    onchange?: (value: T) => void
  }
  let { label, options, value = $bindable(), onchange }: Props = $props()

  let group = $state<HTMLDivElement>()

  function select(next: T, focus = false) {
    if (next === value) return
    value = next
    onchange?.(next)
    if (focus) {
      queueMicrotask(() => group?.querySelector<HTMLElement>('[aria-checked="true"]')?.focus())
    }
  }

  function onKeyDown(event: KeyboardEvent) {
    const step =
      event.key === 'ArrowRight' || event.key === 'ArrowDown'
        ? 1
        : event.key === 'ArrowLeft' || event.key === 'ArrowUp'
          ? -1
          : 0
    if (step === 0 || options.length === 0) return
    event.preventDefault()
    const current = options.findIndex((option) => option.value === value)
    const next = options[(current + step + options.length) % options.length]
    if (next) select(next.value, true)
  }
</script>

<!-- A radio group: one tab stop, arrow keys move the selection. -->
<div
  bind:this={group}
  role="radiogroup"
  aria-label={label}
  tabindex="-1"
  onkeydown={onKeyDown}
  class="inline-flex h-8 shrink-0 items-center gap-0.5 rounded-control border border-hairline bg-subtle p-0.5"
>
  {#each options as option (option.value)}
    {@const selected = option.value === value}
    <button
      type="button"
      role="radio"
      aria-checked={selected}
      tabindex={selected ? 0 : -1}
      onclick={() => select(option.value)}
      class={[
        'h-full rounded-[4px] px-3 text-small font-medium whitespace-nowrap',
        'transition-colors duration-[120ms] ease-out',
        selected ? 'bg-surface text-fg ring-1 ring-hairline' : 'text-fg-muted hover:text-fg',
      ]}
    >
      {option.label}
    </button>
  {/each}
</div>
