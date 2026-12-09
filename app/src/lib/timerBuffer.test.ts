import { describe, expect, it } from 'vitest'
import { metaOf, sameMeta, syncBuffer } from './timerBuffer'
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
