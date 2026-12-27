import type { PanelLook } from './layout'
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
  // The live, realistic scenes (scenes.ts).
  {
    id: 'moonlit-sea',
    backendPreset: 'obsidian',
    name: 'Moonlit Sea',
    tagline: 'Real waves under a full moon',
    scheme: 'dark',
    background: 10,
    tokens: {
      bg: '#050a14',
      'bg-elevated': '#0d1522',
      surface: '#152030',
      'surface-hover': '#202e43',
      border: '#1a273a',
      'border-strong': '#324763',
      fg: '#e8eff8',
      'fg-muted': '#98afcb',
      'fg-subtle': '#668ab6',
      accent: '#8fb8e8',
      'accent-fg': '#0c0c0c',
      ok: '#3cc870',
      warn: '#fbbf24',
      danger: '#ef5350',
    },
  },
  {
    id: 'storm-front',
    backendPreset: 'obsidian',
    name: 'Storm Front',
    tagline: 'Thunderheads lit from inside by lightning',
    scheme: 'dark',
    background: 11,
    tokens: {
      bg: '#080b10',
      'bg-elevated': '#11151c',
      surface: '#1b2028',
      'surface-hover': '#272e38',
      border: '#212730',
      'border-strong': '#3c4552',
      fg: '#e9edf3',
      'fg-muted': '#a2acba',
      'fg-subtle': '#7e8da0',
      accent: '#7d9cff',
      'accent-fg': '#0c0c0c',
      ok: '#4ade80',
      warn: '#f5c542',
      danger: '#f0605c',
    },
  },
  {
    id: 'hearth-fire',
    backendPreset: 'obsidian',
    name: 'Hearth Fire',
    tagline: 'Tall flames and sparks over glowing logs',
    scheme: 'dark',
    background: 12,
    tokens: {
      bg: '#0f0603',
      'bg-elevated': '#1d0f08',
      surface: '#2b170d',
      'surface-hover': '#3d2314',
      border: '#341d11',
      'border-strong': '#5d3620',
      fg: '#fbeee2',
      'fg-muted': '#c99e83',
      'fg-subtle': '#b47650',
      accent: '#ff8a2b',
      'accent-fg': '#0c0c0c',
      ok: '#5cc98a',
      warn: '#ffcf4d',
      danger: '#e85a5a',
    },
  },
  {
    id: 'nebula',
    backendPreset: 'obsidian',
    name: 'Nebula',
    tagline: 'Glowing gas and stars far out in space',
    scheme: 'dark',
    background: 13,
    tokens: {
      bg: '#090511',
      'bg-elevated': '#150d1f',
      surface: '#21162c',
      'surface-hover': '#31213f',
      border: '#291b36',
      'border-strong': '#4c345e',
      fg: '#f3eaf8',
      'fg-muted': '#b69bc7',
      'fg-subtle': '#a079b8',
      accent: '#e0568f',
      'accent-fg': '#0c0c0c',
      ok: '#3cc870',
      warn: '#fbbf24',
      danger: '#ef5350',
    },
  },
  {
    id: 'rain-on-glass',
    backendPreset: 'obsidian',
    name: 'Rain on Glass',
    tagline: 'Drops running down a window over city lights',
    scheme: 'dark',
    background: 14,
    tokens: {
      bg: '#0a0a11',
      'bg-elevated': '#14131c',
      surface: '#1e1c28',
      'surface-hover': '#2b2937',
      border: '#24222f',
      'border-strong': '#413d50',
      fg: '#efedf4',
      'fg-muted': '#a8a4b7',
      'fg-subtle': '#8b86a1',
      accent: '#ffb057',
      'accent-fg': '#0c0c0c',
      ok: '#4ade80',
      warn: '#f5c542',
      danger: '#f0605c',
    },
  },
  {
    id: 'lava-flow',
    backendPreset: 'obsidian',
    name: 'Lava Flow',
    tagline: 'Dark crust drifting over molten rock',
    scheme: 'dark',
    background: 15,
    tokens: {
      bg: '#0c0504',
      'bg-elevated': '#180d0a',
      surface: '#251411',
      'surface-hover': '#351e19',
      border: '#2d1915',
      'border-strong': '#512f27',
      fg: '#f8ebe6',
      'fg-muted': '#bc978c',
      'fg-subtle': '#ac7a6d',
      accent: '#ff5426',
      'accent-fg': '#0c0c0c',
      ok: '#5cc98a',
      warn: '#ffcf4d',
      danger: '#e85a5a',
    },
  },
  {
    id: 'golden-dunes',
    backendPreset: 'obsidian',
    name: 'Golden Dunes',
    tagline: 'Wind and low sun over desert ridges',
    scheme: 'dark',
    background: 16,
    tokens: {
      bg: '#140b08',
      'bg-elevated': '#22150f',
      surface: '#301f15',
      'surface-hover': '#432d1e',
      border: '#39261a',
      'border-strong': '#63442d',
      fg: '#fbf0e2',
      'fg-muted': '#ccab8f',
      'fg-subtle': '#b5835b',
      accent: '#e6a13c',
      'accent-fg': '#0c0c0c',
      ok: '#3cc870',
      warn: '#fbbf24',
      danger: '#ef5350',
    },
  },
  {
    id: 'liquid-chrome',
    backendPreset: 'obsidian',
    name: 'Liquid Chrome',
    tagline: 'Slow molten metal under studio lights',
    scheme: 'dark',
    background: 17,
    tokens: {
      bg: '#0a0b0e',
      'bg-elevated': '#16171b',
      surface: '#212328',
      'surface-hover': '#313339',
      border: '#292b30',
      'border-strong': '#4b4f56',
      fg: '#f1f3f6',
      'fg-muted': '#b4b8c0',
      'fg-subtle': '#8b929e',
      accent: '#b9c6da',
      'accent-fg': '#0c0c0c',
      ok: '#4ade80',
      warn: '#f5c542',
      danger: '#f0605c',
    },
  },
  {
    id: 'firefly-meadow',
    backendPreset: 'obsidian',
    name: 'Firefly Meadow',
    tagline: 'Night grass in the wind, full of small lights',
    scheme: 'dark',
    background: 18,
    tokens: {
      bg: '#050c0a',
      'bg-elevated': '#0d1814',
      surface: '#15231e',
      'surface-hover': '#20332b',
      border: '#1a2b24',
      'border-strong': '#324d41',
      fg: '#e9f4ec',
      'fg-muted': '#98b6a7',
      'fg-subtle': '#66937e',
      accent: '#c4e04a',
      'accent-fg': '#0c0c0c',
      ok: '#5cc98a',
      warn: '#ffcf4d',
      danger: '#e85a5a',
    },
  },
  {
    id: 'coral-reef',
    backendPreset: 'obsidian',
    name: 'Coral Reef',
    tagline: 'Sunbeams, fish and coral under the surface',
    scheme: 'dark',
    background: 19,
    tokens: {
      bg: '#03131a',
      'bg-elevated': '#091e26',
      surface: '#0e2931',
      'surface-hover': '#163841',
      border: '#123039',
      'border-strong': '#23515b',
      fg: '#e4f5f6',
      'fg-muted': '#88b8bf',
      'fg-subtle': '#569aa5',
      accent: '#ff7d6b',
      'accent-fg': '#0c0c0c',
      ok: '#3cc870',
      warn: '#fbbf24',
      danger: '#ef5350',
    },
  },
  {
    id: 'crystal-cave',
    backendPreset: 'obsidian',
    name: 'Crystal Cave',
    tagline: 'Light moving through amethyst',
    scheme: 'dark',
    background: 20,
    tokens: {
      bg: '#0b0615',
      'bg-elevated': '#150e23',
      surface: '#201630',
      'surface-hover': '#2e2143',
      border: '#271b3a',
      'border-strong': '#453362',
      fg: '#f1eafa',
      'fg-muted': '#ae99ca',
      'fg-subtle': '#9376bc',
      accent: '#b57bff',
      'accent-fg': '#0c0c0c',
      ok: '#4ade80',
      warn: '#f5c542',
      danger: '#f0605c',
    },
  },
  {
    id: 'black-marble',
    backendPreset: 'obsidian',
    name: 'Black Marble',
    tagline: 'Polished stone with veins of gold',
    scheme: 'dark',
    background: 21,
    tokens: {
      bg: '#0a0a0b',
      'bg-elevated': '#161514',
      surface: '#22201d',
      'surface-hover': '#322f29',
      border: '#2a2723',
      'border-strong': '#4c473e',
      fg: '#f4f1ea',
      'fg-muted': '#b6b0a2',
      'fg-subtle': '#958b78',
      accent: '#d9b45a',
      'accent-fg': '#0c0c0c',
      ok: '#5cc98a',
      warn: '#ffcf4d',
      danger: '#e85a5a',
    },
  },
  {
    id: 'copper-circuit',
    backendPreset: 'obsidian',
    name: 'Copper Circuit',
    tagline: 'Signals running over a dark board',
    scheme: 'dark',
    background: 22,
    tokens: {
      bg: '#040d0c',
      'bg-elevated': '#0e1613',
      surface: '#19201a',
      'surface-hover': '#272c24',
      border: '#20261f',
      'border-strong': '#3e4234',
      fg: '#ecf1ea',
      'fg-muted': '#a8a998',
      'fg-subtle': '#8c8b75',
      accent: '#e08a4c',
      'accent-fg': '#0c0c0c',
      ok: '#3cc870',
      warn: '#fbbf24',
      danger: '#ef5350',
    },
  },
  {
    id: 'ink-smoke',
    backendPreset: 'obsidian',
    name: 'Ink Smoke',
    tagline: 'Teal and magenta ink folding in still water',
    scheme: 'dark',
    background: 23,
    tokens: {
      bg: '#070a12',
      'bg-elevated': '#0d151d',
      surface: '#142029',
      'surface-hover': '#1c2f38',
      border: '#182830',
      'border-strong': '#2b4851',
      fg: '#e8f2f4',
      'fg-muted': '#8fb1b7',
      'fg-subtle': '#60929c',
      accent: '#2cc4c0',
      'accent-fg': '#0c0c0c',
      ok: '#4ade80',
      warn: '#f5c542',
      danger: '#f0605c',
    },
  },
  {
    id: 'above-the-clouds',
    backendPreset: 'obsidian',
    name: 'Above the Clouds',
    tagline: 'A sea of cloud at sundown',
    scheme: 'dark',
    background: 24,
    tokens: {
      bg: '#110a16',
      'bg-elevated': '#1e1320',
      surface: '#2b1c2a',
      'surface-hover': '#3d2837',
      border: '#342230',
      'border-strong': '#5b3c4d',
      fg: '#faedf0',
      'fg-muted': '#c5a2af',
      'fg-subtle': '#ae7c90',
      accent: '#ff9a6b',
      'accent-fg': '#0c0c0c',
      ok: '#5cc98a',
      warn: '#ffcf4d',
      danger: '#e85a5a',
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

/** The surfaces let the scene behind the pages show through, as much as the panels' look (layout.ts) has it. */
const SEE_THROUGH: Record<PanelLook, Record<string, number>> = {
  glass: { bg: 0.45, 'bg-elevated': 0.74, surface: 0.86, 'surface-hover': 0.92 },
  clear: { bg: 0.22, 'bg-elevated': 0.5, surface: 0.68, 'surface-hover': 0.82 },
  solid: { bg: 0.86, 'bg-elevated': 1, surface: 1, 'surface-hover': 1 },
}

function seeThrough(key: string, hex: string): string {
  const look = SEE_THROUGH[document.documentElement.dataset.panels as PanelLook] ?? SEE_THROUGH.glass
  const alpha = look[key]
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
  // An accent of the user's own colours a live scene as well.
  root.dataset.tint = resolved.accent === normalizeHex(active.tokens.accent) ? '' : resolved.accent
  document.dispatchEvent(new CustomEvent('vibe-theme', { detail: { background: active.background } }))
}

export function formatCssTokensSnippet(theme: Theme): string {
  const active = getPreset(detectActivePreset(theme))
  const resolved = resolveEffectiveTokens(theme)
  const lines = THEME_TOKENS.map(({ key }) => `  --${key}: ${resolved[key]};`)
  return `/* VIbe Launcher — ${active.name} Palette */\n:root {\n  color-scheme: ${active.scheme};\n${lines.join('\n')}\n}\n`
}
