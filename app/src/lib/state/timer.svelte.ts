// State of the Timer view. It lives outside the component so that switching
// to another view and back loses nothing.

import { EMPTY_META } from '../timerBuffer'
import type { EntryMeta } from '../types'

class TimerState {
  /** What the next timer will be started with, edited while idle. */
  draft = $state<EntryMeta>({ ...EMPTY_META })
  /** Whether the default activity has been put into the draft yet. */
  draftReady = $state(false)
  /** The default activity the draft was last compared with. */
  draftDefault = $state<number | null>(null)

  /** The fields of the running entry as shown in the card. */
  buffer = $state<EntryMeta>({ ...EMPTY_META })
  /** The running entry the buffer belongs to. */
  bufferId = $state<number | null>(null)

  /** The running entry whose "running for a long time" banner was dismissed. */
  dismissedStaleId = $state<number | null>(null)
}

export const timer = new TimerState()
