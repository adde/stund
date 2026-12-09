import { describe, expect, it } from 'vitest'
import { changeCount, importedMessage, summaryLines } from './tidigText'
import type { TidigImport } from './types'

function report(change: Partial<TidigImport> = {}): TidigImport {
  return {
    newClients: [],
    renamedClients: [],
    unchangedClients: 0,
    newProjects: [],
    renamedProjects: [],
    unchangedProjects: 0,
    newActivities: [],
    renamedActivities: [],
    unchangedActivities: 0,
    skipped: [],
    missingClients: [],
    missingProjects: [],
    ...change,
  }
}

const rename = { from: 'acme ab', to: 'Acme AB' }
const project = { client: 'Acme AB', name: 'Webshop' }

describe('changeCount', () => {
  it('counts what is added and renamed, not what is unchanged, skipped or missing', () => {
    expect(changeCount(report())).toBe(0)
    expect(
      changeCount(
        report({
          unchangedClients: 4,
          skipped: [{ name: 'X', reason: 'Inactive in Tidig.' }],
          missingClients: ['Y'],
        }),
      ),
    ).toBe(0)
    expect(
      changeCount(
        report({
          newClients: ['A', 'B'],
          renamedClients: [rename],
          newProjects: [project],
          renamedProjects: [rename],
          newActivities: ['Support'],
          renamedActivities: [rename],
        }),
      ),
    ).toBe(7)
  })
})

describe('summaryLines', () => {
  it('has a line for each kind the document contains', () => {
    expect(summaryLines(report())).toEqual([])
    expect(
      summaryLines(
        report({
          newClients: ['A', 'B'],
          renamedClients: [rename],
          unchangedClients: 3,
          newActivities: ['Support'],
        }),
      ),
    ).toEqual(['Clients: 2 new, 1 renamed, 3 already here', 'Activities: 1 new'])
    expect(summaryLines(report({ unchangedProjects: 7 }))).toEqual(['Projects: 7 already here'])
  })
})

describe('importedMessage', () => {
  it('lists what was added, with singular forms', () => {
    expect(importedMessage(report({ newClients: ['A'] }))).toBe('Imported 1 client')
    expect(importedMessage(report({ newClients: ['A', 'B'], newActivities: ['Support'] }))).toBe(
      'Imported 2 clients and 1 activity',
    )
    expect(
      importedMessage(
        report({ newClients: ['A'], newProjects: [project, project], newActivities: ['S', 'T'] }),
      ),
    ).toBe('Imported 1 client, 2 projects and 2 activities')
  })

  it('mentions renames', () => {
    expect(importedMessage(report({ newProjects: [project], renamedClients: [rename] }))).toBe(
      'Imported 1 project, renamed 1',
    )
    expect(importedMessage(report({ renamedClients: [rename] }))).toBe(
      'Renamed 1 name to match Tidig',
    )
    expect(importedMessage(report({ renamedClients: [rename], renamedProjects: [rename] }))).toBe(
      'Renamed 2 names to match Tidig',
    )
    expect(importedMessage(report())).toBe('Nothing to import')
  })
})
