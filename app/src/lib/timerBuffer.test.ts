import { describe, expect, it } from 'vitest'
import { followDefault, metaOf, pruneDraft, sameMeta, syncBuffer } from './timerBuffer'
import type { EntryMeta, EntryRow } from './types'

function running(id: number, description: string, ticket = ''): EntryRow {
  return {
    id,
    ticket,
    description,
    project: { id: 3, name: 'Webshop', color: '#3B82F6', clientId: 1, clientName: 'Acme AB' },
    activity: { id: 1, name: 'Programmering' },
    start: 0,
    end: null,
    date: '2026-12-09',
    startTime: '09:00',
    endTime: null,
    endDayOffset: 0,
    seconds: null,
  }
}

const typing: EntryMeta = { projectId: 3, activityId: 1, ticket: '', description: 'PROJ-1 | Fix lo' }

describe('metaOf', () => {
  it('reads the ids of project and activity', () => {
    expect(metaOf(running(7, 'Fix login', 'PROJ-1'))).toEqual({
      projectId: 3,
      activityId: 1,
      ticket: 'PROJ-1',
      description: 'Fix login',
    })
    expect(metaOf({ ...running(7, ''), project: null, activity: null })).toEqual({
      projectId: null,
      activityId: null,
      ticket: '',
      description: '',
    })
  })
})

describe('syncBuffer', () => {
  it('takes the snapshot when no text input has the focus', () => {
    expect(syncBuffer(typing, running(7, 'Fix login', 'PROJ-1'), false, 7)).toEqual(
      metaOf(running(7, 'Fix login', 'PROJ-1')),
    )
  })

  it('keeps the buffer while a text input has the focus', () => {
    expect(syncBuffer(typing, running(7, 'Changed elsewhere'), true, 7)).toBe(typing)
  })

  it('always takes the snapshot when the running entry is another one', () => {
    expect(syncBuffer(typing, running(8, 'New timer'), true, 7)).toEqual(metaOf(running(8, 'New timer')))
    expect(syncBuffer(typing, running(8, 'New timer'), true, null)).toEqual(
      metaOf(running(8, 'New timer')),
    )
  })

  it('leaves the buffer alone when nothing is running', () => {
    expect(syncBuffer(typing, null, false, 7)).toBe(typing)
  })
})

describe('sameMeta', () => {
  it('compares all four fields', () => {
    expect(sameMeta(typing, { ...typing })).toBe(true)
    expect(sameMeta(typing, { ...typing, ticket: 'X' })).toBe(false)
    expect(sameMeta(typing, { ...typing, projectId: null })).toBe(false)
    expect(sameMeta(typing, { ...typing, activityId: 2 })).toBe(false)
    expect(sameMeta(typing, { ...typing, description: '' })).toBe(false)
  })
})

describe('pruneDraft', () => {
  const snapshot = {
    tree: [
      {
        client: { id: 1, name: 'Acme AB', archived: false },
        projects: [{ id: 3, clientId: 1, name: 'Webshop', color: '#3B82F6', archived: false }],
      },
    ],
    activities: [{ id: 1, name: 'Programmering', archived: false }],
  }

  it('keeps a draft whose project and activity can still be picked', () => {
    expect(pruneDraft(typing, snapshot)).toBe(typing)
    const empty: EntryMeta = { projectId: null, activityId: null, ticket: '', description: '' }
    expect(pruneDraft(empty, snapshot)).toBe(empty)
  })

  it('clears a project that was archived or deleted', () => {
    expect(pruneDraft(typing, { ...snapshot, tree: [] })).toEqual({ ...typing, projectId: null })
    expect(pruneDraft({ ...typing, projectId: 99 }, snapshot)).toEqual({ ...typing, projectId: null })
  })

  it('clears an activity that was archived or deleted', () => {
    expect(pruneDraft(typing, { ...snapshot, activities: [] })).toEqual({ ...typing, activityId: null })
  })

  it('keeps the text', () => {
    const pruned = pruneDraft(typing, { tree: [], activities: [] })
    expect(pruned.description).toBe(typing.description)
    expect(pruned).toEqual({ ...typing, projectId: null, activityId: null })
  })
})

describe('followDefault', () => {
  it('moves a draft that still has the old default to the new one', () => {
    expect(followDefault(typing, 1, 4)).toEqual({ ...typing, activityId: 4 })
    expect(followDefault({ ...typing, activityId: null }, null, 4).activityId).toBe(4)
  })

  it('leaves a draft alone where another activity was picked', () => {
    const picked: EntryMeta = { ...typing, activityId: 2 }
    expect(followDefault(picked, 1, 4)).toBe(picked)
  })

  it('returns the same draft when the default did not change', () => {
    expect(followDefault(typing, 1, 1)).toBe(typing)
  })
})
