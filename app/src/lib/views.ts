import type { LucideIcon } from '@lucide/svelte'
import Download from '@lucide/svelte/icons/download'
import Folder from '@lucide/svelte/icons/folder'
import Tag from '@lucide/svelte/icons/tag'
import Timer from '@lucide/svelte/icons/timer'
import type { ViewId } from './types'

export interface ViewInfo {
  id: ViewId
  label: string
  icon: LucideIcon
}

/** The views, in sidebar order. `Cmd+1` … `Cmd+4` follow this order. */
export const VIEWS: readonly ViewInfo[] = [
  { id: 'timer', label: 'Timer', icon: Timer },
  { id: 'projects', label: 'Projects', icon: Folder },
  { id: 'activities', label: 'Activities', icon: Tag },
  { id: 'export', label: 'Export', icon: Download },
]
