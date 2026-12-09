// State of the Projects and Activities views.

import { api } from '../api'
import type { Catalog } from '../types'
import { errorMessage, toast } from './app.svelte'

class CatalogState {
  /** `null` until it has been loaded. */
  data = $state<Catalog | null>(null)
  /** The "Show archived" switch, shared by both views. */
  showArchived = $state(false)
  /** The filter text of the Projects view. */
  filter = $state('')
  /** Whether the Projects view leaves out clients that have no projects. */
  onlyWithProjects = $state(false)
  /** The palette offered for projects; fetched once from the backend. */
  colors = $state<string[]>([])
}

export const catalog = new CatalogState()

/** Fetches the catalog as the "Show archived" switch asks for it. */
export async function loadCatalog(): Promise<void> {
  try {
    if (catalog.colors.length === 0) catalog.colors = await api.projectColors()
    catalog.data = await api.getCatalog(catalog.showArchived)
  } catch (error) {
    toast(errorMessage(error), 'error')
  }
}
