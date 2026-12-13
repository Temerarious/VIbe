import type { BackendPresetId, PresetId, Theme, Values } from './types'

export interface ThemeTokenMeta {
  key: string
  label: string
  group: 'core' | 'detail'
}

export interface PalettePreset {
  id: PresetId
  backendPreset: BackendPresetId
  name: string
  tagline: string
  scheme: 'dark' | 'light'
  /** Which drawn scene sits behind the pages (`background.ts`). */
  background: number
  tokens: Record<string, string>
}

export const THEME_TOKENS: ThemeTokenMeta[] = [
  { key: 'bg', label: 'Base', group: 'core' },
  { key: 'surface', label: 'Surface', group: 'core' },
  { key: 'fg', label: 'Text', group: 'core' },
  { key: 'accent', label: 'Accent', group: 'core' },
  { key: 'bg-elevated', label: 'Panel', group: 'detail' },
  { key: 'surface-hover', label: 'Surface Hover', group: 'detail' },
  { key: 'border', label: 'Hairline', group: 'detail' },
  { key: 'border-strong', label: 'Strong Border', group: 'detail' },
  { key: 'fg-muted', label: 'Muted Text', group: 'detail' },
  { key: 'fg-subtle', label: 'Subtle Text', group: 'detail' },
  { key: 'accent-fg', label: 'Accent Text', group: 'detail' },
  { key: 'ok', label: 'Ready / OK', group: 'detail' },
  { key: 'warn', label: 'Caution', group: 'detail' },
  { key: 'danger', label: 'Error', group: 'detail' },
]

export const CORE_TOKEN_KEYS = ['bg', 'surface', 'fg', 'accent'] as const

export const PALETTE_PRESETS: PalettePreset[] = [
  {
    id: 'night-coast',
    backendPreset: 'obsidian',
    name: 'Night Coast',
    tagline: 'Violet sky over a dark city on the water',
    scheme: 'dark',
    background: 0,
    tokens: {
      bg: '#0e0816',
      'bg-elevated': '#1a1224',
      surface: '#281c36',
      'surface-hover': '#382c45',
      border: '#2f2739',
      'border-strong': '#544960',
      fg: '#eee8f6',
      'fg-muted': '#9e92b2',
      'fg-subtle': '#6c627b',
      accent: '#c82834',
      'accent-fg': '#ffffff',
      ok: '#34c45c',
      warn: '#fbbf24',
      danger: '#de4848',
    },
  },
  {
    id: 'aurora',
    backendPreset: 'obsidian',
    name: 'Aurora',
    tagline: 'Green and violet curtains over a night sky',
    scheme: 'dark',
    background: 1,
    tokens: {
      bg: '#060c18',
      'bg-elevated': '#0e1826',
      surface: '#182638',
      'surface-hover': '#283647',
      border: '#232e3a',
      'border-strong': '#445360',
      fg: '#e2f2f0',
      'fg-muted': '#8caab0',
      'fg-subtle': '#5d737b',
      accent: '#30c896',
      'accent-fg': '#0c0c0c',
      ok: '#34c45c',
      warn: '#fbbf24',
      danger: '#de4848',
    },
  },
  {
    id: 'ember',
    backendPreset: 'obsidian',
    name: 'Ember',
    tagline: 'Embers rising from a low fire',
    scheme: 'dark',
    background: 2,
    tokens: {
      bg: '#100906',
      'bg-elevated': '#20140e',
      surface: '#322016',
      'surface-hover': '#423026',
      border: '#362923',
      'border-strong': '#5e4c42',
      fg: '#f8eade',
      'fg-muted': '#b49680',
      'fg-subtle': '#7b6555',
      accent: '#ec7024',
      'accent-fg': '#ffffff',
      ok: '#34c45c',
      warn: '#fbbf24',
      danger: '#de4848',
    },
  },
  {
    id: 'deep-ocean',
    backendPreset: 'obsidian',
    name: 'Deep Ocean',
    tagline: 'Light from above, bubbles rising',
    scheme: 'dark',
    background: 3,
    tokens: {
      bg: '#040e1a',
      'bg-elevated': '#0a1c2c',
      surface: '#122a40',
      'surface-hover': '#223a4f',
      border: '#1f3141',
      'border-strong': '#3f5569',
      fg: '#e0eefa',
      'fg-muted': '#86a4be',
      'fg-subtle': '#587085',
      accent: '#2896e6',
      'accent-fg': '#ffffff',
      ok: '#34c45c',
      warn: '#fbbf24',
      danger: '#de4848',
    },
  },
  {
    id: 'neon-grid',
    backendPreset: 'obsidian',
    name: 'Neon Grid',
    tagline: 'A striped sun on a glowing grid',
    scheme: 'dark',
    background: 4,
    tokens: {
      bg: '#0c061c',
      'bg-elevated': '#180e2e',
      surface: '#261844',
      'surface-hover': '#372953',
      border: '#2e2443',
      'border-strong': '#54466d',
      fg: '#f6e8ff',
      'fg-muted': '#a892c8',
      'fg-subtle': '#71618c',
      accent: '#ff3cac',
      'accent-fg': '#ffffff',
      ok: '#34c45c',
      warn: '#fbbf24',
      danger: '#de4848',
    },
  },
  {
    id: 'forest-mist',
    backendPreset: 'obsidian',
    name: 'Forest Mist',
    tagline: 'Hills of pines fading into mist',
    scheme: 'dark',
    background: 5,
    tokens: {
      bg: '#08100c',
      'bg-elevated': '#121e16',
      surface: '#1c2c20',
      'surface-hover': '#2c3c30',
      border: '#27332b',
      'border-strong': '#48584b',
      fg: '#e6f2e4',
      'fg-muted': '#92aa92',
      'fg-subtle': '#627463',
      accent: '#6cbe5c',
      'accent-fg': '#0c0c0c',
      ok: '#34c45c',
      warn: '#fbbf24',
      danger: '#de4848',
    },
  },
  {
    id: 'carbon',
    backendPreset: 'obsidian',
    name: 'Carbon',
    tagline: 'Fine diagonal weave and one soft light',
    scheme: 'dark',
    background: 6,
    tokens: {
      bg: '#0c0c0e',
      'bg-elevated': '#18181c',
      surface: '#26262c',
      'surface-hover': '#36363c',
      border: '#2d2d31',
      'border-strong': '#525257',
      fg: '#ececf0',
      'fg-muted': '#9696a0',
      'fg-subtle': '#66666d',
      accent: '#e8e8ec',
      'accent-fg': '#0c0c0c',
      ok: '#34c45c',
      warn: '#fbbf24',
      danger: '#de4848',
    },
  },
  {
    id: 'sakura-dusk',
    backendPreset: 'obsidian',
    name: 'Sakura Dusk',
    tagline: 'A pale moon, falling petals',
    scheme: 'dark',
    background: 7,
    tokens: {
      bg: '#160c1a',
      'bg-elevated': '#26162a',
      surface: '#38223c',
      'surface-hover': '#48324b',
      border: '#3b2b3e',
      'border-strong': '#634e64',
      fg: '#fcecf4',
      'fg-muted': '#be9cb4',
      'fg-subtle': '#836a7e',
      accent: '#f482aa',
      'accent-fg': '#0c0c0c',
      ok: '#34c45c',
      warn: '#fbbf24',
      danger: '#de4848',
    },
  },
  {
    id: 'glacier',
    backendPreset: 'obsidian',
    name: 'Glacier',
    tagline: 'Pale peaks, drifting snow',
    scheme: 'dark',
    background: 8,
    tokens: {
      bg: '#0a121c',
      'bg-elevated': '#14202e',
      surface: '#203042',
      'surface-hover': '#304051',
      border: '#293543',
      'border-strong': '#4c5b6b',
      fg: '#eaf4fc',
      'fg-muted': '#96acc0',
      'fg-subtle': '#657687',
      accent: '#78cef0',
      'accent-fg': '#0c0c0c',
      ok: '#34c45c',
      warn: '#fbbf24',
      danger: '#de4848',
    },
  },
  {
    id: 'solar-flare',
    backendPreset: 'obsidian',
    name: 'Solar Flare',
    tagline: "A great sun's rim and its arcs",
    scheme: 'dark',
    background: 9,
    tokens: {
      bg: '#120604',
      'bg-elevated': '#24100a',
      surface: '#381a10',
      'surface-hover': '#482b20',
      border: '#3a261f',
      'border-strong': '#64493d',
      fg: '#fff0dc',
      'fg-muted': '#c49e78',
      'fg-subtle': '#86694f',
      accent: '#ffc430',
      'accent-fg': '#0c0c0c',
      ok: '#34c45c',
      warn: '#fbbf24',
      danger: '#de4848',
    },
  },
]

const HEX_RE = /^#[\da-f]{6}$/i

export function isValidHex(value: string): boolean {
  return HEX_RE.test(value.trim())
}

export function normalizeHex(value: string): string {
  return value.trim().toLowerCase()
}

/** The theme a new install starts with. */
export const DEFAULT_PRESET: PresetId = 'night-coast'

export function getPreset(id: PresetId): PalettePreset {
  return PALETTE_PRESETS.find(preset => preset.id === id) ?? PALETTE_PRESETS[0]
}

function sameColor(a: string | undefined, b: string): boolean {
  return typeof a === 'string' && a.toLowerCase() === b.toLowerCase()
}

/** How many of a preset's colours the saved theme keeps unchanged. */
function matchingTokens(colors: Values, preset: PalettePreset): number {
  return THEME_TOKENS.filter(({ key }) => sameColor(colors[key], preset.tokens[key])).length
}

/**
 * The theme the saved colours come from: every VIbe theme is saved as its
 * whole palette, so the one with the most colours in common (all of them,
 * unless some were edited). No colours saved: the default theme.
 */
export function detectActivePreset(theme: Theme): PresetId {
  if (Object.keys(theme.colors).length === 0) return DEFAULT_PRESET
  let best = PALETTE_PRESETS[0]
  let bestCount = -1
  for (const preset of PALETTE_PRESETS) {
    const count = matchingTokens(theme.colors, preset)
    if (count > bestCount) {
      best = preset
      bestCount = count
    }
  }
  return best.id
}

export function hasCustomTokenOverrides(theme: Theme): boolean {
  if (Object.keys(theme.colors).length === 0) return false
  const preset = getPreset(detectActivePreset(theme))
  return matchingTokens(theme.colors, preset) !== THEME_TOKENS.length
}

export function buildThemeForPreset(id: PresetId): Theme {
  const preset = getPreset(id)
  return {
    preset: preset.backendPreset,
    colors: { ...preset.tokens },
  }
}

export function resolveEffectiveTokens(theme: Theme): Record<string, string> {
  const base = getPreset(detectActivePreset(theme)).tokens
  const resolved: Record<string, string> = { ...base }
  for (const { key } of THEME_TOKENS) {
    const override = theme.colors[key]
    if (override && isValidHex(override)) {
      resolved[key] = normalizeHex(override)
    }
  }
  return resolved
}

export function contrastInkForHex(hex: string): string {
  const clean = hex.replace('#', '')
  const r = Number.parseInt(clean.slice(0, 2), 16)
  const g = Number.parseInt(clean.slice(2, 4), 16)
  const b = Number.parseInt(clean.slice(4, 6), 16)
  const luminance = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255
  return luminance > 0.54 ? '#0c0c0c' : '#ffffff'
}

/** The surfaces let the scene behind the pages show through. */
const SEE_THROUGH: Record<string, number> = { bg: 0.45, 'bg-elevated': 0.74, surface: 0.86, 'surface-hover': 0.92 }

function seeThrough(key: string, hex: string): string {
  const alpha = SEE_THROUGH[key]
  if (alpha === undefined || !isValidHex(hex)) return hex
  const c = hex.replace('#', '')
  const [r, g, b] = [0, 2, 4].map(i => Number.parseInt(c.slice(i, i + 2), 16))
  return `rgba(${r}, ${g}, ${b}, ${alpha})`
}

export function applyThemeToDocument(theme: Theme): void {
  const root = document.documentElement
  const active = getPreset(detectActivePreset(theme))
  root.dataset.theme = active.id
  root.dataset.background = String(active.background)
  const resolved = resolveEffectiveTokens(theme)
  for (const { key } of THEME_TOKENS) {
    root.style.setProperty('--' + key, seeThrough(key, resolved[key]))
  }
  root.style.setProperty('--bg-solid', resolved.bg)
  document.dispatchEvent(new CustomEvent('vibe-theme', { detail: { background: active.background } }))
}

export function formatCssTokensSnippet(theme: Theme): string {
  const active = getPreset(detectActivePreset(theme))
  const resolved = resolveEffectiveTokens(theme)
  const lines = THEME_TOKENS.map(({ key }) => `  --${key}: ${resolved[key]};`)
  return `/* VIbe Launcher — ${active.name} Palette */\n:root {\n  color-scheme: ${active.scheme};\n${lines.join('\n')}\n}\n`
}
