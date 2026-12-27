// The scene behind the launcher's pages, one per theme (palette.ts
// `background`): drawn by code, so the launcher ships no pictures. Ported
// from the egui launcher's theme backgrounds; they drift slowly and stay dark
// so text in front reads. The live scenes (from 10 on) are in scenes.ts.

import { drawLiveScene, FIRST_LIVE_SCENE } from './scenes'

type RGB = [number, number, number]

const rgb = (r: number, g: number, b: number): RGB => [r, g, b]
const css = (c: RGB, a = 1) => `rgba(${c[0]},${c[1]},${c[2]},${Math.max(0, Math.min(1, a))})`
const mix = (a: RGB, b: RGB, t: number): RGB => [0, 1, 2].map(i => a[i] + (b[i] - a[i]) * t) as RGB

/** A stable pseudo-random number in 0..1 for `i` (the egui launcher's). */
function hash(i: number): number {
  let x = (Math.imul(i >>> 0, 0x9e3779b9) ^ 0x85ebca6b) >>> 0
  x ^= x >>> 15
  x = Math.imul(x, 0x2c1b3c6d) >>> 0
  x ^= x >>> 12
  x = Math.imul(x, 0x297a2d39) >>> 0
  x ^= x >>> 15
  return (x & 0x00ffffff) / 16_777_216
}

/** Each theme's accent, for the scenes that use it. */
const ACCENTS: RGB[] = [
  rgb(200, 40, 52), rgb(48, 200, 150), rgb(236, 112, 36), rgb(40, 150, 230), rgb(255, 60, 172),
  rgb(108, 190, 92), rgb(232, 232, 236), rgb(244, 130, 170), rgb(120, 206, 240), rgb(255, 196, 48),
]

interface Scene {
  g: CanvasRenderingContext2D
  w: number
  h: number
  unit: number
  t: number
}

function gradient(s: Scene, y0: number, y1: number, stops: [number, RGB, number?][]): void {
  const grad = s.g.createLinearGradient(0, y0, 0, y1)
  for (const [at, c, a] of stops) grad.addColorStop(at, css(c, a ?? 1))
  s.g.fillStyle = grad
  s.g.fillRect(0, y0, s.w, y1 - y0)
}

function glow(s: Scene, x: number, y: number, rx: number, ry: number, c: RGB, a: number): void {
  const { g } = s
  g.save()
  g.translate(x, y)
  g.scale(1, ry / Math.max(rx, 1))
  const grad = g.createRadialGradient(0, 0, 0, 0, 0, rx)
  grad.addColorStop(0, css(c, a))
  grad.addColorStop(1, css(c, 0))
  g.fillStyle = grad
  g.beginPath()
  g.arc(0, 0, rx, 0, Math.PI * 2)
  g.fill()
  g.restore()
}

function dot(s: Scene, x: number, y: number, r: number, color: string): void {
  s.g.fillStyle = color
  s.g.beginPath()
  s.g.arc(x, y, Math.max(r, 0.3), 0, Math.PI * 2)
  s.g.fill()
}

function stars(s: Scene, count: number, topShare: number, seed: number): void {
  for (let i = 0; i < count; i++) {
    const x = hash(seed + i * 3) * s.w
    const y = hash(seed + i * 3 + 1) * s.h * topShare
    const tw = 0.55 + 0.45 * (Math.sin(s.t * 0.8 + hash(seed + i * 3 + 2) * 40) * 0.5 + 0.5)
    dot(s, x, y, (0.5 + hash(seed + i * 7) * 1.1) * s.unit, `rgba(255,255,255,${(150 * tw) / 255})`)
  }
}

/** The shape under a line of points, down to the bottom. */
function silhouette(s: Scene, c: RGB, pts: [number, number][]): void {
  const { g } = s
  g.fillStyle = css(c)
  g.beginPath()
  g.moveTo(pts[0][0], s.h)
  for (const [x, y] of pts) g.lineTo(x, y)
  g.lineTo(pts[pts.length - 1][0], s.h)
  g.closePath()
  g.fill()
}

/** A wavy band: bright along `y(x)`, fading above and below and at the ends. */
function ribbon(s: Scene, c: RGB, a: number, thick: number, y: (x: number) => number): void {
  const { g } = s
  const n = 64
  for (let k = 0; k < n; k++) {
    const t0 = k / n
    const t1 = (k + 1) / n
    const fade = Math.pow(Math.sin(((t0 + t1) / 2) * Math.PI), 0.6)
    const y0 = y(t0)
    const top = y0 - thick * 1.6
    const grad = g.createLinearGradient(0, top, 0, y0 + thick * 0.5)
    grad.addColorStop(0, css(c, 0))
    grad.addColorStop(1.6 / 2.1, css(c, a * fade))
    grad.addColorStop(1, css(c, 0))
    g.fillStyle = grad
    g.fillRect(t0 * s.w, top, (t1 - t0) * s.w + 1, thick * 2.1)
  }
}

function line(s: Scene, pts: [number, number][], width: number, color: string): void {
  const { g } = s
  g.strokeStyle = color
  g.lineWidth = width
  g.beginPath()
  pts.forEach(([x, y], i) => (i ? g.lineTo(x, y) : g.moveTo(x, y)))
  g.stroke()
}

function draw(s: Scene, index: number): void {
  const { w, h, unit, t } = s
  const at = (x: number, y: number): [number, number] => [x * w, y * h]
  switch (index % 10) {
    case 0: { // Night Coast: violet sky over a dark city on the water.
      gradient(s, 0, h, [[0, rgb(10, 4, 22)], [0.55, rgb(46, 14, 62)], [0.78, rgb(70, 16, 50)], [1, rgb(12, 4, 12)]])
      stars(s, 90, 0.5, 11)
      glow(s, 0.5 * w, 0.78 * h, w * 0.55, h * 0.3, rgb(190, 90, 255), 0.35)
      glow(s, 0.5 * w, 0.8 * h, w * 0.25, h * 0.12, ACCENTS[0], 0.35)
      const pts: [number, number][] = [at(0, 0.8)]
      const lit: [number, number, number][] = []
      let x = 0
      let i = 0
      while (x < 1) {
        const bw = ((10 + hash(300 + i) * 26) * Math.max(unit, 0.5)) / Math.max(w, 1)
        const middle = 1 - Math.min(Math.abs(x - 0.5) * 1.3, 0.85)
        const top = 0.8 - (0.025 + Math.pow(hash(400 + i), 1.8) * 0.22) * middle
        pts.push(at(x, top), at(Math.min(x + bw, 1), top))
        lit.push([x, bw, top])
        x += bw
        i++
      }
      pts.push(at(1, 0.8))
      silhouette(s, rgb(8, 4, 14), pts)
      lit.forEach(([x0, bw, top], k) => {
        const rows = Math.floor(((0.8 - top) * h) / (6 * Math.max(unit, 0.5)))
        for (let r = 0; r < Math.min(rows, 14); r++) {
          const seed = 2000 + k * 31 + r
          if (hash(seed) > 0.32) continue
          const y = top + 0.012 + (r * (0.8 - top - 0.02)) / Math.max(rows, 1)
          const wx = x0 + bw * (0.25 + 0.5 * hash(seed + 7))
          const c = hash(seed + 13) > 0.7 ? rgb(120, 220, 255) : rgb(255, 170, 220)
          dot(s, wx * w, y * h, 0.9 * Math.max(unit, 0.5), css(c, 0.6))
        }
      })
      gradient(s, 0.8 * h, h, [[0, rgb(24, 8, 34)], [1, rgb(6, 2, 8)]])
      for (let k = 0; k < 14; k++) {
        const y = 0.82 + k * 0.013
        const shift = Math.sin(t * 0.3 + k) * 0.02
        const half = 0.22 - k * 0.012
        line(s, [at(0.5 - half + shift, y), at(0.5 + half + shift, y)], 1.2 * unit, css(rgb(220, 120, 255), 0.22))
      }
      break
    }
    case 1: { // Aurora: green and violet curtains over a night sky.
      gradient(s, 0, h, [[0, rgb(2, 6, 18)], [0.6, rgb(6, 20, 36)], [1, rgb(4, 10, 16)]])
      stars(s, 140, 0.8, 21)
      const curtains: [number, RGB][] = [[0, rgb(60, 255, 170)], [1, rgb(80, 200, 255)], [2, rgb(170, 100, 255)]]
      for (const [k, c] of curtains) {
        const base = 0.32 + k * 0.08
        ribbon(s, c, 0.55 - k * 0.1, h * 0.16, x => h * (base + 0.06 * Math.sin(x * 7 + t * 0.15 + k) + 0.03 * Math.sin(x * 17 - t * 0.1)))
      }
      silhouette(s, rgb(2, 6, 10), [at(0, 0.86), at(0.2, 0.82), at(0.42, 0.85), at(0.65, 0.8), at(0.85, 0.84), at(1, 0.82)])
      break
    }
    case 2: { // Ember: embers rising from a low fire.
      gradient(s, 0, h, [[0, rgb(10, 5, 4)], [0.6, rgb(28, 10, 6)], [1, rgb(70, 22, 8)]])
      glow(s, 0.5 * w, 1.05 * h, w * 0.7, h * 0.45, rgb(255, 110, 30), 0.45)
      glow(s, 0.2 * w, h, w * 0.3, h * 0.2, rgb(255, 70, 20), 0.3)
      for (let k = 0; k < 110; k++) {
        const speed = 0.02 + hash(70 + k) * 0.04
        const y = 1 - ((hash(80 + k) + t * speed) % 1)
        const x = hash(90 + k) + 0.02 * Math.sin(t * 0.5 + k)
        const life = Math.pow(y, 0.7)
        const c = mix(rgb(255, 210, 90), rgb(255, 80, 20), hash(100 + k))
        dot(s, (x % 1) * w, y * h, (0.8 + hash(110 + k) * 1.6) * unit, css(c, 0.75 * life))
      }
      break
    }
    case 3: { // Deep Ocean: light from above, bubbles rising.
      gradient(s, 0, h, [[0, rgb(10, 50, 80)], [0.45, rgb(6, 24, 44)], [1, rgb(2, 6, 14)]])
      for (let k = 0; k < 7; k++) {
        const x = 0.1 + k * 0.14 + 0.02 * Math.sin(t * 0.2 + k)
        const spread = 0.05 + hash(40 + k) * 0.06
        const grad = s.g.createLinearGradient(0, 0, 0, 0.85 * h)
        grad.addColorStop(0, css(rgb(140, 220, 255), 0.14))
        grad.addColorStop(1, css(rgb(140, 220, 255), 0))
        s.g.fillStyle = grad
        s.g.beginPath()
        s.g.moveTo((x - 0.01) * w, 0)
        s.g.lineTo((x + 0.01) * w, 0)
        s.g.lineTo((x + spread) * w, 0.85 * h)
        s.g.lineTo((x - spread) * w, 0.85 * h)
        s.g.fill()
      }
      for (let k = 0; k < 60; k++) {
        const y = 1 - ((hash(500 + k) + t * (0.01 + hash(510 + k) * 0.02)) % 1)
        const x = hash(520 + k) + 0.01 * Math.sin(t + k)
        s.g.strokeStyle = css(rgb(170, 230, 255), 0.35)
        s.g.lineWidth = 0.8 * unit
        s.g.beginPath()
        s.g.arc(x * w, y * h, (1 + hash(530 + k) * 3) * unit, 0, Math.PI * 2)
        s.g.stroke()
      }
      silhouette(s, rgb(2, 8, 14), [at(0, 0.92), at(0.3, 0.88), at(0.55, 0.93), at(0.8, 0.89), at(1, 0.92)])
      break
    }
    case 4: { // Neon Grid: a striped sun on a glowing grid.
      gradient(s, 0, 0.62 * h, [[0, rgb(8, 2, 24)], [0.5 / 0.62, rgb(40, 8, 60)], [1, rgb(80, 14, 70)]])
      gradient(s, 0.62 * h, h, [[0, rgb(10, 2, 24)], [1, rgb(4, 0, 12)]])
      stars(s, 70, 0.45, 41)
      const sx = 0.5 * w
      const sy = 0.52 * h
      const r = Math.min(h, w) * 0.17
      glow(s, sx, sy, r * 2.2, r * 2.2, rgb(255, 60, 172), 0.3)
      const slices = 22
      for (let k = 0; k < slices; k++) {
        const y0 = -r + (2 * r * k) / slices
        const y1 = y0 + (2 * r) / slices
        const gap = y0 > 0 ? (y0 / r) * ((2 * r) / slices) * 0.8 : 0
        const ym = (y0 + y1) / 2
        const half = Math.sqrt(Math.max(r * r - ym * ym, 0))
        const c = mix(rgb(200, 150, 80), rgb(190, 40, 120), (y0 + r) / (2 * r))
        const bottom = Math.min(sy + y1, 0.62 * h)
        if (bottom - (sy + y0 + gap) > 0) {
          s.g.fillStyle = css(c)
          s.g.fillRect(sx - half, sy + y0 + gap, half * 2, bottom - (sy + y0 + gap))
        }
      }
      const horizon = 0.62
      const ink = css(rgb(255, 60, 200), 0.55)
      for (let k = 0; k < 14; k++) {
        const z = Math.pow((k + ((t * 0.4) % 1)) / 14, 2.2)
        const y = horizon + (1 - horizon) * z
        line(s, [at(0, y), at(1, y)], 1.2 * unit, ink)
      }
      for (let k = -12; k <= 12; k++) line(s, [at(0.5 + k * 0.035, horizon), at(0.5 + k * 0.16, 1)], 1.2 * unit, ink)
      break
    }
    case 5: { // Forest Mist: hills of pines fading into mist.
      gradient(s, 0, h, [[0, rgb(16, 30, 30)], [0.5, rgb(30, 50, 44)], [1, rgb(6, 14, 10)]])
      glow(s, 0.7 * w, 0.3 * h, w * 0.25, h * 0.25, rgb(220, 240, 210), 0.15)
      for (let layer = 0; layer < 4; layer++) {
        const base = 0.5 + layer * 0.12
        const c = mix(rgb(52, 80, 70), rgb(6, 16, 10), layer / 3)
        const pts: [number, number][] = []
        const trees = 26 + layer * 6
        for (let k = 0; k <= trees; k++) {
          const x = k / trees
          const ground = base + 0.03 * Math.sin(x * 6 + layer)
          const tall = 0.05 + hash(700 + layer * 100 + k) * 0.08
          pts.push(at(x - 0.5 / trees, ground), at(x, ground - tall))
        }
        pts.push(at(1, base))
        silhouette(s, c, pts)
        glow(s, (0.3 + 0.4 * Math.abs(Math.sin(t * 0.03 + layer))) * w, (base + 0.02) * h, w * 0.5, h * 0.06, rgb(200, 220, 210), 0.1)
      }
      break
    }
    case 6: { // Carbon: fine diagonal weave and one soft light.
      gradient(s, 0, h, [[0, rgb(22, 22, 26)], [1, rgb(8, 8, 10)]])
      const step = 14 * Math.max(unit, 0.5)
      s.g.strokeStyle = 'rgba(255,255,255,0.027)'
      s.g.lineWidth = 1
      s.g.beginPath()
      for (let x = -h; x < w; x += step) {
        s.g.moveTo(x, h)
        s.g.lineTo(x + h, 0)
      }
      s.g.stroke()
      glow(s, 0.85 * w, 0.15 * h, w * 0.45, h * 0.45, rgb(255, 255, 255), 0.06)
      glow(s, 0.1 * w, 0.95 * h, w * 0.4, h * 0.3, rgb(120, 130, 150), 0.08)
      line(s, [at(0, 0.88), at(1, 0.7)], 1.5 * unit, 'rgba(255,255,255,0.07)')
      break
    }
    case 7: { // Sakura Dusk: a pale moon, falling petals.
      gradient(s, 0, h, [[0, rgb(26, 12, 40)], [0.55, rgb(70, 26, 70)], [1, rgb(30, 10, 24)]])
      stars(s, 50, 0.4, 61)
      glow(s, 0.75 * w, 0.25 * h, h * 0.3, h * 0.3, rgb(255, 200, 230), 0.25)
      dot(s, 0.75 * w, 0.25 * h, h * 0.07, css(rgb(255, 232, 240)))
      line(s, [at(0, 0.12), at(0.12, 0.16), at(0.24, 0.14), at(0.34, 0.2)], 3 * unit, css(rgb(30, 10, 20)))
      for (let k = 0; k < 90; k++) {
        const fall = (hash(800 + k) + t * (0.01 + hash(810 + k) * 0.02)) % 1
        const x = (hash(820 + k) + 0.05 * Math.sin(t * 0.3 + k) + fall * 0.1) % 1
        const c = mix(rgb(255, 170, 200), rgb(255, 220, 235), hash(830 + k))
        const r = (1.5 + hash(840 + k) * 2) * unit
        const a = t * 0.8 + k
        const [dx, dy] = [Math.cos(a) * r * 0.6, Math.sin(a) * r * 0.6]
        const [px, py] = [x * w, fall * h]
        s.g.fillStyle = css(c, 0.7)
        s.g.beginPath()
        s.g.moveTo(px + dx, py + dy)
        s.g.lineTo(px - dy * 0.5, py + dx * 0.5)
        s.g.lineTo(px - dx, py - dy)
        s.g.lineTo(px + dy * 0.5, py - dx * 0.5)
        s.g.fill()
      }
      silhouette(s, rgb(20, 6, 18), [at(0, 0.9), at(0.25, 0.85), at(0.5, 0.9), at(0.75, 0.86), at(1, 0.9)])
      break
    }
    case 8: { // Glacier: pale peaks, drifting snow.
      gradient(s, 0, h, [[0, rgb(14, 26, 44)], [0.6, rgb(40, 64, 90)], [1, rgb(12, 20, 30)]])
      stars(s, 40, 0.3, 81)
      const layers: [number, RGB][] = [[0, rgb(70, 100, 130)], [1, rgb(40, 62, 86)], [2, rgb(18, 30, 44)]]
      for (const [layer, c] of layers) {
        const base = 0.72 + layer * 0.09
        const peaks = 5 + layer * 2
        const pts: [number, number][] = [at(0, base)]
        for (let k = 0; k < peaks; k++) {
          const x0 = k / peaks
          const x1 = (k + 1) / peaks
          const top = base - 0.12 - (hash(950 + layer * 20 + k) * 0.2) / (layer + 1)
          pts.push(at((x0 + x1) / 2, top), at(x1, base - 0.02))
        }
        silhouette(s, c, pts)
        if (layer === 0) line(s, pts, 1.5 * unit, css(rgb(220, 240, 255), 0.4))
      }
      for (let k = 0; k < 80; k++) {
        const y = (hash(1000 + k) + t * 0.02 * (0.5 + hash(1010 + k))) % 1
        const x = (hash(1020 + k) + 0.03 * Math.sin(t * 0.4 + k)) % 1
        dot(s, x * w, y * h, (0.6 + hash(1030 + k)) * unit, 'rgba(255,255,255,0.43)')
      }
      break
    }
    default: { // Solar Flare: a great sun's rim and its arcs.
      gradient(s, 0, h, [[0, rgb(10, 2, 2)], [0.7, rgb(40, 8, 4)], [1, rgb(80, 20, 6)]])
      const cx = 0.5 * w
      const cy = 1.55 * h
      const r = Math.max(w, h) * 0.9
      glow(s, cx, cy, r * 1.25, r * 1.25, rgb(255, 120, 20), 0.5)
      dot(s, cx, cy, r, css(rgb(150, 40, 8)))
      s.g.strokeStyle = css(rgb(255, 210, 80), 0.9)
      s.g.lineWidth = 3 * unit
      s.g.beginPath()
      s.g.arc(cx, cy, r, 0, Math.PI * 2)
      s.g.stroke()
      for (let k = 0; k < 9; k++) {
        const a = -Math.PI / 2 + (k - 4) * 0.09 + 0.01 * Math.sin(t * 0.3 + k)
        const [ox, oy] = [Math.cos(a), Math.sin(a)]
        const [sx, sy] = [cx + ox * r, cy + oy * r]
        const height = (0.05 + hash(1100 + k) * 0.1) * h
        const span = (0.02 + hash(1110 + k) * 0.04) * w
        const pts: [number, number][] = []
        for (let q = 0; q <= 16; q++) {
          const u = q / 16
          const lift = Math.sin(u * Math.PI) * height
          pts.push([sx - oy * u * span + ox * lift, sy + ox * u * span + oy * lift])
        }
        line(s, pts, 2 * unit, css(rgb(255, 200, 80), 0.55))
      }
      stars(s, 40, 0.5, 91)
    }
  }
  // A gentle darkening at the edges, so content in front reads.
  gradient(s, 0, h * 0.12, [[0, rgb(0, 0, 0), 0.35], [1, rgb(0, 0, 0), 0]])
  gradient(s, h * 0.88, h, [[0, rgb(0, 0, 0), 0], [1, rgb(0, 0, 0), 0.35]])
}

/** The accent of the user's own that colours a live scene, if there is one. */
function tint(): RGB | null {
  const hex = document.documentElement.dataset.tint ?? ''
  if (!/^#[0-9a-f]{6}$/i.test(hex)) return null
  return [1, 3, 5].map(i => Number.parseInt(hex.slice(i, i + 2), 16)) as RGB
}

/** A live scene, over the whole of `s`; the plain first scene without WebGL. */
function drawLive(s: Scene, index: number): HTMLCanvasElement | null {
  const accent = tint()
  const picture = drawLiveScene(index, s.w, s.h, s.t, accent ?? [0, 0, 0], accent ? 0.7 : 0)
  if (!picture) {
    draw(s, 0)
    return null
  }
  s.g.imageSmoothingQuality = 'high'
  s.g.drawImage(picture, 0, 0, s.w, s.h)
  gradient(s, 0, s.h * 0.12, [[0, rgb(0, 0, 0), 0.35], [1, rgb(0, 0, 0), 0]])
  gradient(s, s.h * 0.88, s.h, [[0, rgb(0, 0, 0), 0], [1, rgb(0, 0, 0), 0.35]])
  return picture
}

/**
 * The same scene as a banner (the egui launcher's `paint_banner`): drawn for
 * a taller rect and shown through the strip, so it keeps its proportions; the
 * strip shows the band where most scenes have their horizon (about 55 % to
 * 85 % down).
 */
function drawBanner(canvas: HTMLCanvasElement, index: number, t: number, ratio: number, live: HTMLCanvasElement | null): void {
  const w = canvas.clientWidth
  const h = canvas.clientHeight
  if (w === 0 || h === 0) return
  if (canvas.width !== Math.round(w * ratio) || canvas.height !== Math.round(h * ratio)) {
    canvas.width = Math.round(w * ratio)
    canvas.height = Math.round(h * ratio)
  }
  const g = canvas.getContext('2d')
  if (!g) return
  const tall = Math.max(h / 0.3, h)
  g.setTransform(ratio, 0, 0, ratio, 0, 0)
  g.clearRect(0, 0, w, h)
  if (live) {
    // A piece from the middle of the picture already drawn for the page.
    const part = Math.min(live.height * 0.55, (live.width * h) / w)
    const wide = (part * w) / h
    g.drawImage(live, (live.width - wide) / 2, live.height * 0.62 - part / 2, wide, part, 0, 0, w, h)
    return
  }
  g.save()
  g.beginPath()
  g.rect(0, 0, w, h)
  g.clip()
  g.translate(0, -tall * 0.55)
  const unit = Math.max(0.35, Math.min(2, Math.min(w, tall * 1.6) / 900))
  draw({ g, w, h: tall, unit, t }, index)
  g.restore()
}

/**
 * Puts the scene behind the page: a fixed canvas under everything, redrawn
 * about 20 times a second while the window shows (the scenes move slowly),
 * and on resize or a change of theme. A live scene stands still while a game
 * runs, so the graphics card is the game's, and where Windows is set to show
 * no animations.
 */
export function startBackground(): void {
  const canvas = document.createElement('canvas')
  canvas.id = 'vibe-background'
  canvas.setAttribute('aria-hidden', 'true')
  document.body.prepend(canvas)
  const g = canvas.getContext('2d')
  if (!g) return
  let last = 0
  // The clock the scenes run by, and what the last picture showed.
  let t = 0
  let shown = ''
  const calm = window.matchMedia('(prefers-reduced-motion: reduce)')
  const frame = (now: number) => {
    requestAnimationFrame(frame)
    if (document.hidden || now - last < 50) return
    const root = document.documentElement.dataset
    const index = Number(root.background ?? '0') || 0
    const still = index >= FIRST_LIVE_SCENE && (root.playing === 'true' || calm.matches)
    // After a pause the scene goes on from where it stood.
    if (!still) t += Math.min((now - last) / 1000, 0.25)
    last = now
    const banner = document.getElementById('brand-banner-scene')
    const strip = banner instanceof HTMLCanvasElement && banner.clientWidth > 0 ? banner : null
    const shows = [index, root.tint, window.innerWidth, window.innerHeight, window.devicePixelRatio, strip?.clientWidth, strip?.width].join()
    if (still && shows === shown) return
    shown = shows
    const ratio = Math.min(window.devicePixelRatio || 1, 2)
    const w = window.innerWidth
    const h = window.innerHeight
    if (canvas.width !== Math.round(w * ratio) || canvas.height !== Math.round(h * ratio)) {
      canvas.width = Math.round(w * ratio)
      canvas.height = Math.round(h * ratio)
    }
    g.setTransform(ratio, 0, 0, ratio, 0, 0)
    const unit = Math.max(0.35, Math.min(2, Math.min(w, h * 1.6) / 900))
    let live: HTMLCanvasElement | null = null
    if (index >= FIRST_LIVE_SCENE) live = drawLive({ g, w, h, unit, t }, index)
    else draw({ g, w, h, unit, t }, index)
    if (strip) drawBanner(strip, index, t, ratio, live)
  }
  requestAnimationFrame(frame)
}
