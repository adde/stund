// The contrast rule of the design system, checked against the tokens in
// app.css: text reaches 4.5 : 1 on its background, icons and control
// boundaries 3 : 1, in both light and dark.

/// <reference types="node" />
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'

const css = readFileSync(new URL('../app.css', import.meta.url), 'utf8')

type Rgba = [number, number, number, number]
type Tokens = Record<string, string>

/** The custom properties declared in the first rule that follows `marker`. */
function tokensAfter(marker: string): Tokens {
  const start = css.indexOf(marker)
  if (start === -1) throw new Error(`"${marker}" not found in app.css`)
  const open = css.indexOf('{', start + marker.length)
  const body = css.slice(open + 1, css.indexOf('}', open))
  const tokens: Tokens = {}
  for (const match of body.matchAll(/(--[\w-]+):\s*([^;]+);/g)) {
    const [, name, value] = match
    if (name && value) tokens[name] = value.trim()
  }
  return tokens
}

const light = tokensAfter(':root,\n[data-theme="light"]')
const dark = tokensAfter('\n[data-theme="dark"]')
const darkFromSystem = tokensAfter(':root:not([data-theme="light"])')

function parse(value: string): Rgba {
  const hex = /^#([0-9a-f]{6})$/i.exec(value)
  if (hex?.[1]) {
    const n = parseInt(hex[1], 16)
    return [(n >> 16) & 255, (n >> 8) & 255, n & 255, 1]
  }
  const rgb = /^rgb\((\d+) (\d+) (\d+)(?: \/ ([\d.]+))?\)$/.exec(value)
  if (rgb) return [Number(rgb[1]), Number(rgb[2]), Number(rgb[3]), Number(rgb[4] ?? 1)]
  throw new Error(`Cannot read the colour "${value}"`)
}

/** Paints the colours on top of each other, first one at the bottom. */
function flatten(tokens: Tokens, layers: string[]): Rgba {
  let result: Rgba = [255, 255, 255, 1]
  for (const name of layers) {
    const value = tokens[name]
    if (!value) throw new Error(`Unknown token ${name}`)
    const [r, g, b, a] = parse(value)
    result = [
      r * a + result[0] * (1 - a),
      g * a + result[1] * (1 - a),
      b * a + result[2] * (1 - a),
      1,
    ]
  }
  return result
}

function luminance([r, g, b]: Rgba): number {
  const channel = (value: number) => {
    const c = value / 255
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
  }
  return 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

function contrast(tokens: Tokens, foreground: string, background: string[]): number {
  const bg = flatten(tokens, background)
  const fg = flatten(tokens, [...background, foreground])
  const [hi, lo] = [luminance(fg), luminance(bg)].sort((a, b) => b - a) as [number, number]
  return (hi + 0.05) / (lo + 0.05)
}

/** Text and the background it is actually used on. */
const TEXT: Array<[string, string[]]> = [
  ['--fg', ['--bg']],
  ['--fg', ['--bg-sidebar']],
  ['--fg', ['--bg-surface']],
  ['--fg', ['--bg-subtle']],
  ['--fg', ['--bg-sidebar', '--bg-active']], // selected sidebar item
  ['--fg', ['--bg', '--bg-hover']], // hovered row
  ['--fg-muted', ['--bg']],
  ['--fg-muted', ['--bg-sidebar']],
  ['--fg-muted', ['--bg-surface']],
  ['--fg-muted', ['--bg-subtle']],
  ['--fg-muted', ['--bg', '--bg-hover']],
  ['--fg-muted', ['--bg-sidebar', '--bg-hover']],
  ['--fg-muted', ['--bg', '--bg-active']], // neutral pill
  ['--fg-muted', ['--bg-surface', '--bg-active']],
  ['--on-accent', ['--accent-fill']], // primary button
  ['--on-accent', ['--accent-fill-hover']],
  ['--on-accent', ['--danger-fill']], // danger button, stop button
  ['--on-accent', ['--danger-fill-hover']],
  ['--accent-text', ['--bg']],
  ['--accent-text', ['--bg-surface']],
  ['--accent-text', ['--bg', '--accent-soft']], // accent pill
  ['--accent-text', ['--bg-surface', '--accent-soft']],
  ['--danger', ['--bg']],
  ['--danger', ['--bg-surface']],
  ['--warning', ['--bg']],
  ['--warning', ['--bg-surface']],
  ['--warning', ['--bg', '--warning-soft']], // warning pill and export warning
  ['--warning', ['--bg-surface', '--warning-soft']],
]

/** Icons, indicators and control boundaries. */
const NON_TEXT: Array<[string, string[]]> = [
  ['--running', ['--bg-sidebar']], // running dot
  ['--running', ['--bg-surface']], // running bar on the timer card
  ['--fg-muted', ['--bg']], // icons
  ['--fg-faint', ['--bg']], // placeholders, decorative icons
  ['--fg-faint', ['--bg-surface']], // the idle clock
  ['--fg-faint', ['--bg-subtle']], // placeholders in text fields
  ['--border-strong', ['--bg']], // input borders
  ['--border-strong', ['--bg-surface']],
  ['--accent-fill', ['--bg']], // primary button against the page
  ['--accent-fill', ['--bg-surface']],
  ['--accent', ['--bg']], // selection marks, focus ring colour
  ['--accent', ['--bg-surface']],
]

describe.each([
  ['light', light],
  ['dark', dark],
])('contrast in %s mode', (_mode, tokens) => {
  it.each(TEXT)('%s on %j reaches 4.5 : 1', (foreground, background) => {
    expect(contrast(tokens, foreground, background)).toBeGreaterThanOrEqual(4.5)
  })

  it.each(NON_TEXT)('%s on %j reaches 3 : 1', (foreground, background) => {
    expect(contrast(tokens, foreground, background)).toBeGreaterThanOrEqual(3)
  })
})

describe('the two copies of the dark tokens', () => {
  it('are identical', () => {
    // CSS cannot share one block between the system setting and the
    // `data-theme` override, so app.css holds the dark values twice.
    expect(darkFromSystem).toEqual(dark)
  })

  it('define the same tokens as light mode', () => {
    expect(Object.keys(dark).sort()).toEqual(Object.keys(light).sort())
  })
})
