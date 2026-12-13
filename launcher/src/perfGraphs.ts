// Live performance graph while the game runs: frame rate, CPU, GPU, RAM and
// VRAM as coloured lines on one quiet graph, with their figures in a boxed
// list on its right. The figures come from the layer's once-a-second
// "usage:" log line (VIbe-gpu `host.rs`), the same ones its F9 counter
// shows, and from the frame metrics (`frameMetrics.ts`).
//
// The lines do not share a unit, so each is drawn against its own full
// scale: CPU and GPU in percent, RAM and VRAM as a share of the PC's memory
// and of the card's budget, the frame rate against the session's highest.
// The list gives the real figures; hovering the graph shows that second's.

export interface Usage {
  /** VIbe's share of all logical processors, percent. */
  cpu: number
  /** The whole PC's processor use, percent. */
  pc: number
  /** How busy the graphics card was with VIbe's work, percent. */
  gpu: number
  /** VIbe's private memory in RAM, and the PC's physical memory, GB. */
  ramGb: number
  ramTotalGb: number
  /** The card's own memory in use by VIbe, and its budget, GB. */
  vramGb: number
  vramBudgetGb: number
}

export interface Sample {
  fps: number | null
  frameMs: number | null
  usage: Usage | null
}

const NUM = '(\\d+(?:\\.\\d+)?)'
const USAGE = new RegExp(
  `\\busage: cpu ${NUM}% pc ${NUM}%, gpu ${NUM}%, ram ${NUM} / ${NUM} GB, vram ${NUM} / ${NUM} GB\\b`,
)

/** The figures of a layer "usage:" line, or null for any other line. */
export function parseUsage(text: string): Usage | null {
  const m = text.match(USAGE)
  if (!m) return null
  const v = m.slice(1).map(Number)
  if (!v.every(Number.isFinite)) return null
  const [cpu, pc, gpu, ramGb, ramTotalGb, vramGb, vramBudgetGb] = v
  return { cpu, pc, gpu, ramGb, ramTotalGb, vramGb, vramBudgetGb }
}

/** Seconds of history the graph shows. */
export const HISTORY_SECONDS = 180

export class PerfHistory {
  samples: Sample[] = []
  latest: Usage | null = null
  /** When the latest usage line came; older than a few seconds is stale. */
  latestAt = 0

  reset(): void {
    this.samples = []
    this.latest = null
    this.latestAt = 0
  }

  noteUsage(usage: Usage): void {
    this.latest = usage
    this.latestAt = Date.now()
  }

  /** One sample a second (the launcher's live timer). */
  tick(fps: number | null, frameMs: number | null): void {
    const fresh = this.latest && Date.now() - this.latestAt < 5000 ? this.latest : null
    this.samples.push({ fps, frameMs, usage: fresh })
    if (this.samples.length > HISTORY_SECONDS) this.samples.splice(0, this.samples.length - HISTORY_SECONDS)
  }
}

type Tx = (text: string, ...args: (string | number)[]) => string

interface Line {
  id: string
  label: string
  color: string
  /** 0..1 of the line's own scale, per sample. */
  points: (number | null)[]
  /** The figure the list shows for sample `i`. */
  value: (i: number) => string
}

const pct = (v: number) => `${v.toFixed(0)}%`
const share = (part: number, whole: number) => (whole > 0 ? Math.min(1, part / whole) : null)

function linesOf(history: PerfHistory, tx: Tx): Line[] {
  const s = history.samples
  const at = <T>(i: number, f: (x: Sample) => T | null | undefined): T | null => (s[i] ? f(s[i]) ?? null : null)
  const peakFps = Math.max(60, ...s.map(x => x.fps ?? 0))
  const fpsScale = Math.ceil((peakFps * 1.1) / 10) * 10
  return [
    {
      id: 'fps',
      label: tx('Frame rate'),
      color: 'var(--perf-fps)',
      points: s.map(x => (x.fps == null ? null : Math.min(1, x.fps / fpsScale))),
      value: i => {
        const fps = at(i, x => x.fps)
        const ms = at(i, x => x.frameMs)
        return fps == null ? '—' : `${fps.toFixed(0)} FPS${ms != null ? ` · ${ms.toFixed(1)} ms` : ''}`
      },
    },
    {
      id: 'cpu',
      label: tx('CPU'),
      color: 'var(--perf-cpu)',
      points: s.map(x => (x.usage ? x.usage.cpu / 100 : null)),
      value: i => {
        const u = at(i, x => x.usage)
        return u ? `${pct(u.cpu)} · ${tx('PC {0}%', u.pc.toFixed(0))}` : '—'
      },
    },
    {
      id: 'gpu',
      label: tx('GPU'),
      color: 'var(--perf-gpu)',
      points: s.map(x => (x.usage ? x.usage.gpu / 100 : null)),
      value: i => {
        const u = at(i, x => x.usage)
        return u ? pct(u.gpu) : '—'
      },
    },
    {
      id: 'ram',
      label: tx('RAM'),
      color: 'var(--perf-ram)',
      points: s.map(x => (x.usage ? share(x.usage.ramGb, x.usage.ramTotalGb) : null)),
      value: i => {
        const u = at(i, x => x.usage)
        return u ? `${u.ramGb.toFixed(1)} / ${u.ramTotalGb.toFixed(0)} GB` : '—'
      },
    },
    {
      id: 'vram',
      label: tx('VRAM'),
      color: 'var(--perf-vram)',
      points: s.map(x => (x.usage ? share(x.usage.vramGb, x.usage.vramBudgetGb) : null)),
      value: i => {
        const u = at(i, x => x.usage)
        return u ? `${u.vramGb.toFixed(1)} / ${u.vramBudgetGb.toFixed(1)} GB` : '—'
      },
    },
  ]
}

/** The graph's markup: the plot, and on its right a box with the session's
 * time in a bar (filled in by `main.ts`) above the list of figures. */
export function graphsHtml(tx: Tx): string {
  return `
    <section class="perf-graphs" id="perf-graphs" aria-label="${tx('Performance graphs')}">
      <div class="perf-plot">
        <canvas id="perf-canvas" aria-hidden="true"></canvas>
        <span class="perf-cursor" id="perf-cursor" hidden></span>
      </div>
      <div class="perf-box">
        <div class="perf-running" id="telemetry-elapsed" role="status"></div>
        <dl class="perf-values" id="perf-values" aria-live="off"></dl>
      </div>
    </section>`
}

/** Which second the list shows: null for the latest, else seconds back. */
let hoverBack: number | null = null
let lastHistory: PerfHistory | null = null
let lastTx: Tx | null = null

/** Draws the graph and the list from `history`. Cheap: once a second. */
export function drawGraphs(history: PerfHistory, tx: Tx): void {
  lastHistory = history
  lastTx = tx
  const canvas = document.getElementById('perf-canvas') as HTMLCanvasElement | null
  if (!canvas) return
  const lines = linesOf(history, tx)
  paint(canvas, lines)
  drawValues(lines, history)
  wireHover(canvas)
}

function drawValues(lines: Line[], history: PerfHistory): void {
  const box = document.getElementById('perf-values')
  if (!box) return
  const n = history.samples.length
  const i = hoverBack == null ? n - 1 : n - 1 - hoverBack
  // The line above the figures stays, empty while they are the latest, so
  // the box keeps its height as the pointer comes and goes.
  const when = `<div class="perf-when">${hoverBack == null || !lastTx ? '' : lastTx('{0} s ago', hoverBack)}</div>`
  box.classList.toggle('is-past', hoverBack != null)
  box.innerHTML = when + lines.map(line => `
        <div class="perf-row">
          <dt><i style="background:${line.color}"></i>${line.label}</dt>
          <dd>${line.value(i)}</dd>
        </div>`).join('')
}

function paint(canvas: HTMLCanvasElement, lines: Line[]): void {
  const dpr = window.devicePixelRatio || 1
  const w = canvas.clientWidth
  const h = canvas.clientHeight
  if (w === 0 || h === 0) return
  if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
    canvas.width = Math.round(w * dpr)
    canvas.height = Math.round(h * dpr)
  }
  const g = canvas.getContext('2d')
  if (!g) return
  g.setTransform(dpr, 0, 0, dpr, 0, 0)
  g.clearRect(0, 0, w, h)
  const style = getComputedStyle(canvas)
  const pad = 3
  const plotH = h - pad * 2
  const y = (v: number) => pad + plotH - v * plotH
  const step = w / (HISTORY_SECONDS - 1)
  // A recessive grid at the quarters of every line's scale.
  g.strokeStyle = style.getPropertyValue('--line').trim() || 'rgba(255,255,255,0.08)'
  g.lineWidth = 1
  for (const f of [0.25, 0.5, 0.75]) {
    const gy = Math.round(pad + plotH * f) + 0.5
    g.beginPath()
    g.moveTo(0, gy)
    g.lineTo(w, gy)
    g.stroke()
  }
  for (const line of lines) {
    const color = style.getPropertyValue(line.color.slice(4, -1)).trim() || '#ffffff'
    const n = line.points.length
    const x = (i: number) => w - (n - 1 - i) * step
    g.strokeStyle = color
    g.lineWidth = 2
    g.lineJoin = 'round'
    g.lineCap = 'round'
    g.beginPath()
    let open = false
    line.points.forEach((v, i) => {
      if (v == null) {
        open = false
        return
      }
      if (open) g.lineTo(x(i), y(v))
      else g.moveTo(x(i), y(v))
      open = true
    })
    g.stroke()
  }
}

const wired = new WeakSet<HTMLCanvasElement>()

/** Hovering the plot shows that second's figures in the list. */
function wireHover(canvas: HTMLCanvasElement): void {
  if (wired.has(canvas)) return
  wired.add(canvas)
  const cursor = document.getElementById('perf-cursor')
  const redraw = () => {
    if (lastHistory && lastTx) drawValues(linesOf(lastHistory, lastTx), lastHistory)
  }
  canvas.addEventListener('pointerleave', () => {
    hoverBack = null
    if (cursor) cursor.hidden = true
    redraw()
  })
  canvas.addEventListener('pointermove', event => {
    const n = lastHistory?.samples.length ?? 0
    const rect = canvas.getBoundingClientRect()
    const step = rect.width / (HISTORY_SECONDS - 1)
    const back = Math.round((rect.right - event.clientX) / step)
    if (back < 0 || back >= n) {
      hoverBack = null
      if (cursor) cursor.hidden = true
    } else {
      hoverBack = back
      if (cursor) {
        cursor.hidden = false
        cursor.style.left = `${rect.width - back * step}px`
      }
    }
    redraw()
  })
}
