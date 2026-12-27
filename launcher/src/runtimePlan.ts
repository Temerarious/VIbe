import type { Hardware, Package } from './types'

export function vendor(gpu?: Hardware): 'nvidia' | 'amd' | 'intel' | 'unknown' {
  switch (gpu?.vendorId) {
    case 0x10de: return 'nvidia'
    case 0x1002: return 'amd'
    case 0x8086: return 'intel'
  }
  const name = gpu?.gpu ?? ''
  if (/nvidia|geforce|rtx|gtx/i.test(name)) return 'nvidia'
  if (/amd|radeon/i.test(name)) return 'amd'
  if (/intel|\barc\b/i.test(name)) return 'intel'
  return 'unknown'
}

/** An NVIDIA card's RTX series (20 to 50) by its name; 0 for an RTX card whose
 * name does not say, null for any other card. */
export function rtxSeries(gpu?: Hardware): number | null {
  if (vendor(gpu) !== 'nvidia') return null
  const name = gpu?.gpu ?? ''
  if (/\b(GTX|GT|MX)\s*\d/i.test(name)) return null
  const model = Number(/RTX\s*(\d{4})\b/i.exec(name)?.[1] ?? 0)
  return Math.floor(model / 100)
}

/** What a runtime is to this PC. Automatic setup gets the first three. */
export type RuntimeTag =
  | 'needed' // VIbe does not start without it.
  | 'recommended' // The best of its kind for this card.
  | 'chosen' // Not the best here, but the player's settings use it.
  | 'optional'
  | 'unsuited' // It does nothing on this card.

export interface Selection {
  upscaler: string
  generator: string
  generation: string
  rr: string
  int8: boolean
}

type Maker = 'dlss' | 'fsr' | 'xess'

/** The upscaler and frame generator a card does best (`recommend.rs`). */
function bestMaker(gpu?: Hardware): Maker {
  if (rtxSeries(gpu) !== null) return 'dlss'
  return vendor(gpu) === 'intel' ? 'xess' : 'fsr'
}

function maker(gpu: Hardware | undefined, value: string): Maker | null {
  if (value === 'off') return null
  // DLSS needs an RTX card.
  if (value === 'fsr' || value === 'xess' || (value === 'dlss' && rtxSeries(gpu) !== null)) return value
  return bestMaker(gpu)
}

/** Whose generated frames the settings ask for. Auto: the best one for the card, whatever the upscaler is. */
export function frameMaker(gpu: Hardware | undefined, { generator }: Pick<Selection, 'generator'>): Maker {
  const automatic = generator === 'default' || generator === 'auto'
  return automatic ? bestMaker(gpu) : maker(gpu, generator) ?? bestMaker(gpu)
}

/** Whether this card makes more than one frame to each of the title's (3x, 4x). */
export function manyFrames(gpu: Hardware | undefined, by: Maker): boolean {
  if (by === 'fsr') return false
  if (by === 'xess') return vendor(gpu) === 'intel'
  // (0: an RTX card whose name does not say its series.)
  return [0, 50].includes(rtxSeries(gpu) ?? -1)
}

/** What `id` is to this card, whatever the settings say. */
function forCard(id: string, gpu: Hardware | undefined): RuntimeTag {
  if (id === 'agility') return 'needed'
  // The card is not known yet: nothing is said of it.
  if (!gpu) return 'optional'
  const series = rtxSeries(gpu)
  const best = bestMaker(gpu)
  switch (id) {
    case 'dlss':
    case 'streamline':
      return best === 'dlss' ? 'recommended' : 'unsuited'
    case 'dlss-rr':
      return best === 'dlss' ? 'optional' : 'unsuited'
    case 'dlss-int8':
      // Frame generation on these cards comes from it.
      return series === 20 || series === 30 ? 'recommended' : 'unsuited'
    case 'xess':
    case 'fsr':
      return best === id ? 'recommended' : 'optional'
  }
  return 'optional'
}

/** The runtimes the settings use. */
function bySettings(gpu: Hardware, selected: Selection): Set<string> {
  const wanted = new Set<string>()
  const up = maker(gpu, selected.upscaler)
  if (up) wanted.add(up)
  if (up === 'dlss') {
    if (selected.rr === 'on') wanted.add('dlss-rr')
    if (selected.int8) wanted.add('dlss-int8')
  }
  if (!['default', 'off'].includes(selected.generation)) {
    const fg = frameMaker(gpu, selected)
    wanted.add(fg)
    if (fg === 'dlss') wanted.add('streamline')
  }
  return wanted
}

/** Which runtimes this PC should have. */
export function runtimePlan(packages: Package[], gpu: Hardware | undefined, selected: Selection) {
  const used = gpu ? bySettings(gpu, selected) : new Set<string>()
  const tags = new Map<string, RuntimeTag>()
  for (const { id } of packages) {
    const tag = forCard(id, gpu)
    tags.set(id, tag === 'optional' && used.has(id) ? 'chosen' : tag)
  }
  const of = (...wanted: RuntimeTag[]) => wanted.flatMap(tag => packages.filter(pkg => tags.get(pkg.id) === tag))
  const recommended = of('needed', 'recommended', 'chosen')
  const optional = of('optional')
  const others = of('unsuited')
  const pending = recommended.filter(pkg => pkg.status !== 'Verified')
  // What the settings ask for and this PC does not have.
  const absent = recommended.filter(pkg => used.has(pkg.id) && pkg.status === 'Missing')
  return { tags, recommended, optional, others, pending, absent, verified: recommended.length - pending.length }
}
