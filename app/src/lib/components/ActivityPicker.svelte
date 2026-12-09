<script lang="ts">
  import type { Activity, ActivityRef } from '../types'
  import Select, { type SelectOption } from './Select.svelte'

  type Props = {
    /** Non-archived activities, in name order. */
    activities: Activity[]
    value: number | null
    /** Keeps an archived selection visible, since it is not in `activities`. */
    current?: ActivityRef | null
    label?: string
    variant?: 'field' | 'ghost'
    class?: string
    onchange: (id: number | null) => void
  }
  let { activities, value, current = null, label, variant = 'ghost', class: className, onchange }: Props =
    $props()

  const options = $derived.by((): SelectOption[] => {
    const result: SelectOption[] = [{ value: '', label: 'No activity' }]
    for (const activity of activities) result.push({ value: String(activity.id), label: activity.name })
    if (current && current.id === value && !activities.some((activity) => activity.id === value)) {
      result.push({ value: String(current.id), label: current.name })
    }
    return result
  })
</script>

<Select
  {label}
  ariaLabel="Activity"
  {variant}
  {options}
  compact={variant === 'ghost'}
  muted={value === null}
  value={value === null ? '' : String(value)}
  onchange={(next) => onchange(next === '' ? null : Number(next))}
  class={className}
/>
