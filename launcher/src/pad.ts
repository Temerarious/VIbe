// Controllers for the launcher's own navigation, as the egui launcher has
// them: the d-pad or left stick moves between controls, A presses, B goes
// back, LB / RB change the main page, LT / RT a page's own tabs, Menu plays
// or stops, Y opens the settings. Read through the window's gamepad API, so
// nothing here reaches the title: a run reads its controller in VIbe itself.

// Standard gamepad layout (Xbox names; PlayStation pads map the same way).
const A = 0
const B = 1
const Y = 3
const LB = 4
const RB = 5
const LT = 6
const RT = 7
const MENU = 9
const UP = 12
const DOWN = 13
const LEFT = 14
const RIGHT = 15

type Dir = 'up' | 'down' | 'left' | 'right'

const FOCUSABLE =
  'button:not(:disabled), input:not(:disabled):not([type="hidden"]), select:not(:disabled), textarea:not(:disabled), a[href], [tabindex]:not([tabindex="-1"])'

function visible(el: HTMLElement): boolean {
  const r = el.getBoundingClientRect()
  if (r.width === 0 || r.height === 0) return false
  const style = getComputedStyle(el)
  return style.visibility !== 'hidden' && style.display !== 'none' && !el.closest('[hidden], [inert]')
}

/** The controls the pad can reach: inside an open dialog when one is open. */
function candidates(): HTMLElement[] {
  const dialog = [...document.querySelectorAll<HTMLDialogElement>('dialog[open]')].pop()
  const root: ParentNode = dialog ?? document
  return [...root.querySelectorAll<HTMLElement>(FOCUSABLE)].filter(visible)
}

function centre(r: DOMRect): [number, number] {
  return [r.left + r.width / 2, r.top + r.height / 2]
}

/** The nearest control in `dir`, favouring ones in line with this one. */
function nextInDirection(from: HTMLElement | null, dir: Dir): HTMLElement | null {
  const all = candidates()
  if (!from || !all.includes(from)) return all[0] ?? null
  const [fx, fy] = centre(from.getBoundingClientRect())
  let best: HTMLElement | null = null
  let bestScore = Infinity
  for (const el of all) {
    if (el === from) continue
    const [x, y] = centre(el.getBoundingClientRect())
    const dx = x - fx
    const dy = y - fy
    const along = dir === 'left' ? -dx : dir === 'right' ? dx : dir === 'up' ? -dy : dy
    const across = dir === 'left' || dir === 'right' ? Math.abs(dy) : Math.abs(dx)
    if (along <= 1) continue
    const score = along + across * 2.5
    if (score < bestScore) {
      bestScore = score
      best = el
    }
  }
  return best
}

let marked: HTMLElement | null = null

function focusOn(el: HTMLElement | null): void {
  if (!el) return
  marked?.classList.remove('pad-focus')
  marked = el
  el.classList.add('pad-focus')
  el.focus({ preventScroll: true })
  el.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: 'smooth' })
}

/** The mouse or keyboard took over: drop the pad's ring. */
function clearMark(): void {
  marked?.classList.remove('pad-focus')
  marked = null
}

function current(): HTMLElement | null {
  const active = document.activeElement
  return active instanceof HTMLElement && active !== document.body ? active : null
}

/** Left and right change a select's choice or a range's value in place. */
function adjust(el: HTMLElement, dir: Dir): boolean {
  if (dir !== 'left' && dir !== 'right') return false
  const step = dir === 'left' ? -1 : 1
  if (el instanceof HTMLSelectElement) {
    const next = Math.max(0, Math.min(el.options.length - 1, el.selectedIndex + step))
    if (next !== el.selectedIndex) {
      el.selectedIndex = next
      el.dispatchEvent(new Event('change', { bubbles: true }))
    }
    return true
  }
  if (el instanceof HTMLInputElement && el.type === 'range') {
    if (step < 0) el.stepDown()
    else el.stepUp()
    el.dispatchEvent(new Event('input', { bubbles: true }))
    el.dispatchEvent(new Event('change', { bubbles: true }))
    return true
  }
  return false
}

function move(dir: Dir): void {
  const from = current()
  if (from && adjust(from, dir)) return
  focusOn(nextInDirection(from, dir))
}

function press(): void {
  const el = current()
  if (!el) {
    focusOn(candidates()[0] ?? null)
    return
  }
  if (el instanceof HTMLInputElement && (el.type === 'text' || el.type === 'number' || el.type === 'search')) {
    el.select()
    return
  }
  el.click()
}

function back(): void {
  const target = current() ?? document.body
  target.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }))
  const dialog = [...document.querySelectorAll<HTMLDialogElement>('dialog[open]')].pop()
  dialog?.close()
}

/** The next or previous button in a tab row (`selector`), clicked. */
function cycle(selector: string, step: number): void {
  const tabs = [...document.querySelectorAll<HTMLElement>(selector)].filter(visible)
  if (tabs.length === 0) return
  const at = tabs.findIndex(t => t.getAttribute('aria-selected') === 'true')
  const next = tabs[(Math.max(at, 0) + step + tabs.length) % tabs.length]
  next.click()
  focusOn(next)
}

function click(selector: string): void {
  const el = [...document.querySelectorAll<HTMLElement>(selector)].find(visible)
  el?.click()
}

/** What kind of pad a gamepad id names, as the egui launcher tells them apart. */
function padKind(id: string): string {
  const name = id.toLowerCase()
  if (/dualsense|dualshock|wireless controller|054c|playstation/.test(name)) return 'PlayStation controller'
  if (/xbox|xinput|045e/.test(name)) return 'Xbox controller'
  return 'Controller'
}

/** The rail's controller line: the pads connected, or none. */
function showPads(label: (text: string) => string): void {
  const line = document.getElementById('pad-status-text')
  const box = document.getElementById('pad-status')
  if (!line || !box) return
  const pads = [...navigator.getGamepads()].filter((p): p is Gamepad => !!p && p.connected)
  const text = pads.length ? pads.map(p => label(padKind(p.id))).join(', ') : label('No controller')
  if (line.textContent !== text) line.textContent = text
  box.classList.toggle('is-connected', pads.length > 0)
}

const REPEAT_DELAY = 380
const REPEAT_EVERY = 110
const DEAD_ZONE = 0.5

export function startPad(label: (text: string) => string = text => text): void {
  window.addEventListener('gamepadconnected', () => showPads(label))
  window.addEventListener('gamepaddisconnected', () => showPads(label))
  // The rail is drawn again on some changes: keep its line current.
  setInterval(() => showPads(label), 1000)
  let last: boolean[] = []
  let held: Dir | null = null
  let heldSince = 0
  let lastRepeat = 0
  window.addEventListener('mousedown', clearMark, true)
  window.addEventListener('keydown', event => {
    if (!event.isTrusted) return
    clearMark()
  }, true)

  const frame = (now: number) => {
    requestAnimationFrame(frame)
    if (!document.hasFocus()) return
    const pad = [...navigator.getGamepads()].find(p => p && p.connected)
    if (!pad) {
      last = []
      held = null
      return
    }
    const down = pad.buttons.map(b => b.pressed)
    const pressed = (i: number) => down[i] && !last[i]
    const [sx, sy] = [pad.axes[0] ?? 0, pad.axes[1] ?? 0]
    const dir: Dir | null =
      down[UP] || sy < -DEAD_ZONE ? 'up'
      : down[DOWN] || sy > DEAD_ZONE ? 'down'
      : down[LEFT] || sx < -DEAD_ZONE ? 'left'
      : down[RIGHT] || sx > DEAD_ZONE ? 'right'
      : null
    if (dir !== held) {
      held = dir
      heldSince = now
      lastRepeat = now
      if (dir) move(dir)
    } else if (dir && now - heldSince > REPEAT_DELAY && now - lastRepeat > REPEAT_EVERY) {
      lastRepeat = now
      move(dir)
    }
    if (pressed(A)) press()
    if (pressed(B)) back()
    if (pressed(LB)) cycle('.nav-item[data-tab]', -1)
    if (pressed(RB)) cycle('.nav-item[data-tab]', 1)
    if (pressed(LT)) cycle('[role="tablist"] [role="tab"]:not(.nav-item)', -1)
    if (pressed(RT)) cycle('[role="tablist"] [role="tab"]:not(.nav-item)', 1)
    if (pressed(MENU)) click('[data-action="hero-play"], [data-action="topbar-launch"]')
    if (pressed(Y)) click('.nav-item[data-tab="Settings"]')
    last = down
  }
  requestAnimationFrame(frame)
}
