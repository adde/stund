// Searching the project tree in the project picker, and the list of the
// Projects view.

import type { CatalogClient, ClientWithProjects } from './types'

/**
 * The clients and projects that match a search. A project matches when the
 * query is part of `"<client> <project>"`, without regard to case; a query
 * that matches the client name therefore keeps all of the client's projects.
 * Clients without a matching project are left out.
 */
export function filterTree(tree: ClientWithProjects[], query: string): ClientWithProjects[] {
  const needle = query.trim().toLowerCase()
  if (needle === '') return tree
  return tree.flatMap(({ client, projects }) => {
    const matching = projects.filter((project) =>
      `${client.name} ${project.name}`.toLowerCase().includes(needle),
    )
    return matching.length > 0 ? [{ client, projects: matching }] : []
  })
}

/**
 * The clients the Projects view shows for a filter text. A client whose own
 * name contains the text keeps all its projects; any other client is kept
 * with the projects whose names contain it, and left out when there are none.
 * With `onlyWithProjects`, clients without a project to show are left out.
 */
export function filterCatalog(
  clients: CatalogClient[],
  query: string,
  onlyWithProjects = false,
): CatalogClient[] {
  const needle = query.trim().toLowerCase()
  return clients.flatMap((entry) => {
    let projects = entry.projects
    if (needle !== '' && !entry.client.name.toLowerCase().includes(needle)) {
      projects = projects.filter(({ project }) => project.name.toLowerCase().includes(needle))
      if (projects.length === 0) return []
    }
    if (onlyWithProjects && projects.length === 0) return []
    return [projects === entry.projects ? entry : { ...entry, projects }]
  })
}
