// Wording of the "Import from Tidig" dialog. What an import does is decided
// by the backend; this only counts and phrases its report.

import type { TidigImport } from './types'

function counted(count: number, singular: string, plural: string): string {
  return `${count} ${count === 1 ? singular : plural}`
}

/** How many things an import adds or renames. Zero means there is nothing to import. */
export function changeCount(report: TidigImport): number {
  return (
    report.newClients.length +
    report.renamedClients.length +
    report.newProjects.length +
    report.renamedProjects.length +
    report.newActivities.length +
    report.renamedActivities.length
  )
}

function kindLine(
  label: string,
  added: number,
  renamed: number,
  unchanged: number,
): string | null {
  if (added + renamed + unchanged === 0) return null
  const parts = []
  if (added > 0) parts.push(`${added} new`)
  if (renamed > 0) parts.push(`${renamed} renamed`)
  if (unchanged > 0) parts.push(`${unchanged} already here`)
  return `${label}: ${parts.join(', ')}`
}

/** One line per kind of thing the document contains, e.g. `Clients: 258 new, 2 already here`. */
export function summaryLines(report: TidigImport): string[] {
  return [
    kindLine('Clients', report.newClients.length, report.renamedClients.length, report.unchangedClients),
    kindLine('Projects', report.newProjects.length, report.renamedProjects.length, report.unchangedProjects),
    kindLine(
      'Activities',
      report.newActivities.length,
      report.renamedActivities.length,
      report.unchangedActivities,
    ),
  ].filter((line) => line !== null)
}

/** The toast after an import: `Imported 258 clients and 17 activities, renamed 2`. */
export function importedMessage(report: TidigImport): string {
  const added = [
    report.newClients.length > 0 && counted(report.newClients.length, 'client', 'clients'),
    report.newProjects.length > 0 && counted(report.newProjects.length, 'project', 'projects'),
    report.newActivities.length > 0 && counted(report.newActivities.length, 'activity', 'activities'),
  ].filter((part) => part !== false)
  const renamed =
    report.renamedClients.length + report.renamedProjects.length + report.renamedActivities.length

  const list =
    added.length > 1 ? `${added.slice(0, -1).join(', ')} and ${added[added.length - 1]}` : added[0]
  if (list && renamed > 0) return `Imported ${list}, renamed ${renamed}`
  if (list) return `Imported ${list}`
  if (renamed > 0) return `Renamed ${counted(renamed, 'name', 'names')} to match Tidig`
  return 'Nothing to import'
}
