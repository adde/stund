// Searching the project tree in the project picker.

import type { ClientWithProjects } from './types'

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
