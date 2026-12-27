import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { isSideways, parseLayout, PANEL_LOOKS, TAB_SIDES, TAB_STYLES, tabSides } from '../src/layout.ts'
import { buildThemeForPreset, detectActivePreset, hasCustomTokenOverrides, PALETTE_PRESETS, THEME_TOKENS } from '../src/palette.ts'
import { FIRST_LIVE_SCENE, LIVE_SCENES } from '../src/scenes.ts'

test('a saved layout is read back, and anything unknown is the usual one', () => {
  const usual = { tabs: 'left', style: 'names', panels: 'glass' }
  for (const text of [null, '', '{', 'null', '7', '[]', '{"tabs":"middle","style":3,"panels":null}']) {
    assert.deepEqual(parseLayout(text), usual, String(text))
  }
  for (const { value: tabs } of TAB_SIDES) for (const { value: style } of TAB_STYLES) for (const { value: panels } of PANEL_LOOKS) {
    assert.deepEqual(parseLayout(JSON.stringify({ tabs, style, panels })), { tabs, style, panels })
  }
  assert.deepEqual(TAB_SIDES.map(s => isSideways(s.value)), [false, true, false, true])
})

test('in a mirrored page the sides are named as they are on the screen', () => {
  assert.deepEqual(tabSides(true).map(s => [s.value, s.label]), [
    ['left', 'Right side'], ['top', 'Top'], ['right', 'Left side'], ['bottom', 'Bottom'],
  ])
  assert.deepEqual(tabSides(false), TAB_SIDES)
})

test('every side of the page but the usual one has its styles', () => {
  const css = readFileSync(new URL('../src/vibe.css', import.meta.url), 'utf8')
  for (const side of ['top', 'right', 'bottom']) assert.ok(css.includes(`html[data-tabs="${side}"] .shell`), side)
})

test('every theme is found again from its saved colors, and has a scene of its own', () => {
  assert.equal(PALETTE_PRESETS.length, 25)
  assert.equal(PALETTE_PRESETS.length, FIRST_LIVE_SCENE + LIVE_SCENES)
  assert.deepEqual(PALETTE_PRESETS.map(p => p.background), [...PALETTE_PRESETS.keys()])
  for (const preset of PALETTE_PRESETS) {
    const theme = buildThemeForPreset(preset.id)
    assert.equal(detectActivePreset(theme), preset.id)
    assert.equal(hasCustomTokenOverrides(theme), false, preset.id)
    assert.deepEqual(Object.keys(preset.tokens).sort(), THEME_TOKENS.map(t => t.key).sort(), preset.id)
    // One color of the user's own keeps the theme, and its scene.
    theme.colors.accent = '#12ab34'
    assert.equal(detectActivePreset(theme), preset.id)
  }
})

test('text on the panels of the live themes is easy to read', () => {
  const light = hex => [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16) / 255)
    .map(v => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4))
    .reduce((sum, v, i) => sum + v * [0.2126, 0.7152, 0.0722][i], 0)
  const contrast = (a, b) => (Math.max(light(a), light(b)) + 0.05) / (Math.min(light(a), light(b)) + 0.05)
  for (const { id, background, tokens } of PALETTE_PRESETS) {
    if (background < FIRST_LIVE_SCENE) continue
    for (const [text, on] of [['fg', 'surface'], ['fg-muted', 'surface'], ['fg-subtle', 'bg'], ['accent-fg', 'accent']]) {
      assert.ok(contrast(tokens[text], tokens[on]) >= 4.5, `${id}: ${text} on ${on}`)
    }
  }
})
