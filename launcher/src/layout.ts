// How the launcher is laid out: where the main tabs sit, how they look and how
// much of the scene the panels let through. Kept with the interface size, on
// this PC only (the page's own storage).

export type TabSide = 'left' | 'top' | 'right' | 'bottom'
export type TabStyle = 'names' | 'icons'
export type PanelLook = 'glass' | 'clear' | 'solid'

export interface Layout {
  tabs: TabSide
  style: TabStyle
  panels: PanelLook
}

export const TAB_SIDES: { value: TabSide; label: string }[] = [
  { value: 'left', label: 'Left side' },
  { value: 'top', label: 'Top' },
  { value: 'right', label: 'Right side' },
  { value: 'bottom', label: 'Bottom' },
]

/**
 * The choices as they are shown. A page read from right to left is mirrored,
 * so its first side, saved as "left", is the right one of the screen.
 */
export function tabSides(rtl: boolean): { value: TabSide; label: string }[] {
  if (!rtl) return TAB_SIDES
  const [left, top, right, bottom] = TAB_SIDES
  return [{ ...left, label: right.label }, top, { ...right, label: left.label }, bottom]
}

export const TAB_STYLES: { value: TabStyle; label: string }[] = [
  { value: 'names', label: 'Icons and names' },
  { value: 'icons', label: 'Icons only' },
]

export const PANEL_LOOKS: { value: PanelLook; label: string }[] = [
  { value: 'glass', label: 'Glass' },
  { value: 'clear', label: 'Clear glass' },
  { value: 'solid', label: 'Solid' },
]

const KEY = 'vibe.layout'

/** A layout from anything: what is missing or unknown is the usual one. */
export function parseLayout(text: string | null): Layout {
  let saved: Partial<Record<keyof Layout, unknown>> = {}
  try {
    const value: unknown = JSON.parse(text ?? '{}')
    if (value && typeof value === 'object') saved = value
  } catch {
    // Not ours, or damaged: the usual layout.
  }
  const one = <T extends string>(choices: { value: T }[], value: unknown): T =>
    choices.find(choice => choice.value === value)?.value ?? choices[0].value
  return {
    tabs: one(TAB_SIDES, saved.tabs),
    style: one(TAB_STYLES, saved.style),
    panels: one(PANEL_LOOKS, saved.panels),
  }
}

let layout: Layout | undefined

export function readLayout(): Layout {
  if (!layout) {
    let text: string | null = null
    try {
      text = localStorage.getItem(KEY)
    } catch {
      // storage unavailable: the usual layout
    }
    layout = parseLayout(text)
  }
  return layout
}

export function writeLayout(change: Partial<Record<keyof Layout, string>>): Layout {
  layout = parseLayout(JSON.stringify({ ...readLayout(), ...change }))
  try {
    localStorage.setItem(KEY, JSON.stringify(layout))
  } catch {
    // storage unavailable: the choice lasts for this session only
  }
  return layout
}

/** Tabs along the top or the bottom go sideways. */
export const isSideways = (side: TabSide): boolean => side === 'top' || side === 'bottom'
