import { describe, expect, it } from 'vitest'
import { AppError } from '../types'
import { toAppError } from './tauri'

describe('toAppError', () => {
  it('keeps the kind and message the backend sent', () => {
    const error = toAppError({ kind: 'inUse', message: 'Webshop is used by 12 time entries.' })
    expect(error).toBeInstanceOf(AppError)
    expect(error.kind).toBe('inUse')
    expect(error.message).toBe('Webshop is used by 12 time entries.')
  })

  it('treats anything else as internal', () => {
    expect(toAppError('boom').kind).toBe('internal')
    expect(toAppError('boom').message).toBe('Something went wrong: boom')
    expect(toAppError(new Error('no backend')).message).toBe('Something went wrong: no backend')
    expect(toAppError({ kind: 'weird', message: 'x' }).kind).toBe('internal')
    expect(toAppError(null).kind).toBe('internal')
  })

  it('passes an AppError through', () => {
    const original = new AppError('conflict', 'taken')
    expect(toAppError(original)).toBe(original)
  })
})
