import { describe, expect, it } from 'vitest'
import { filterCatalog, filterTree } from './tree'
import type { CatalogClient, ClientWithProjects } from './types'

function client(id: number, name: string, projects: string[]): ClientWithProjects {
  return {
    client: { id, name, archived: false },
    projects: projects.map((project, index) => ({
      id: id * 10 + index,
      clientId: id,
      name: project,
      color: '#3B82F6',
      archived: false,
    })),
  }
}

const tree = [
  client(1, 'Acme AB', ['Webshop', 'Support']),
  client(2, 'Nordic Fika Co', ['Intranät']),
  client(3, 'Åre Skidklubb', ['Hemsida', 'Medlemsregister']),
  client(4, 'Empty AB', []),
]

const names = (result: ClientWithProjects[]) =>
  result.map(({ client, projects }) => [client.name, ...projects.map((p) => p.name)])

describe('filterTree', () => {
  it('returns everything for an empty query', () => {
    expect(filterTree(tree, '')).toBe(tree)
    expect(filterTree(tree, '   ')).toBe(tree)
  })

  it('matches a project name without regard to case', () => {
    expect(names(filterTree(tree, 'WEBSH'))).toEqual([['Acme AB', 'Webshop']])
  })

  it('handles å, ä and ö', () => {
    expect(names(filterTree(tree, 'intranÄT'))).toEqual([['Nordic Fika Co', 'Intranät']])
    expect(names(filterTree(tree, 'åre'))).toEqual([['Åre Skidklubb', 'Hemsida', 'Medlemsregister']])
  })

  it('keeps all projects of a client whose name matches', () => {
    expect(names(filterTree(tree, 'acme'))).toEqual([['Acme AB', 'Webshop', 'Support']])
  })

  it('matches across the client and project name', () => {
    expect(names(filterTree(tree, 'ab web'))).toEqual([['Acme AB', 'Webshop']])
  })

  it('returns nothing when nothing matches, and leaves out clients without projects', () => {
    expect(filterTree(tree, 'zzz')).toEqual([])
    expect(names(filterTree(tree, 'empty'))).toEqual([])
  })
})

describe('filterCatalog', () => {
  const catalog: CatalogClient[] = tree.map(({ client, projects }) => ({
    client,
    projects: projects.map((project) => ({ project, entryCount: 0 })),
  }))
  const shown = (result: CatalogClient[]) =>
    result.map(({ client, projects }) => [client.name, ...projects.map(({ project }) => project.name)])

  it('returns the same entries without a filter', () => {
    const result = filterCatalog(catalog, '  ')
    expect(result).toEqual(catalog)
    expect(result[0]).toBe(catalog[0])
  })

  it('keeps all projects of a client whose name matches, also one without projects', () => {
    expect(shown(filterCatalog(catalog, 'acme'))).toEqual([['Acme AB', 'Webshop', 'Support']])
    expect(shown(filterCatalog(catalog, 'EMPTY'))).toEqual([['Empty AB']])
  })

  it('keeps only the matching projects of other clients', () => {
    expect(shown(filterCatalog(catalog, 'sida'))).toEqual([['Åre Skidklubb', 'Hemsida']])
    expect(shown(filterCatalog(catalog, 's'))).toEqual([
      ['Acme AB', 'Webshop', 'Support'],
      ['Åre Skidklubb', 'Hemsida', 'Medlemsregister'],
    ])
    expect(filterCatalog(catalog, 'zzz')).toEqual([])
  })

  it('can leave out clients without projects', () => {
    expect(shown(filterCatalog(catalog, '', true)).map(([name]) => name)).toEqual([
      'Acme AB',
      'Nordic Fika Co',
      'Åre Skidklubb',
    ])
    expect(filterCatalog(catalog, 'empty', true)).toEqual([])
  })
})
