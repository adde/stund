// State of the Export view. It lives outside the component so that switching
// views does not reset the chosen period.

import type { Period } from '../exportText'
import type { DateString, ExportPresets, ExportPreview } from '../types'

class ExportState {
  presets = $state<ExportPresets | null>(null)
  period = $state<Period>('thisWeek')
  from = $state<DateString>('')
  to = $state<DateString>('')
  /** What the chosen period would export; `null` until loaded or when the dates are invalid. */
  preview = $state<ExportPreview | null>(null)
  /** Why the chosen dates cannot be exported, shown next to them. */
  error = $state<string | null>(null)
  showAllSkipped = $state(false)
}

export const exportView = new ExportState()
