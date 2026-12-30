// Tools > Mod Settings: one mod at a time, chosen with the arrows, and its
// settings below. Which mods and settings there are comes from the mods' own
// files (core/src/mod_settings.rs); nothing here knows any mod.
import { invoke } from '@tauri-apps/api/core'
import { icons } from './controls'
import { t } from './i18n'
import { esc } from './ui'
import type { Config } from './types'

type Kind =
  | { type: 'toggle'; on: string; off: string }
  | { type: 'number'; min: number | null; max: number | null; step: number | null }
  | { type: 'choice'; options: { value: string; label: string }[] }
  | { type: 'text' }
interface Setting { section: string; key: string; label: string; detail: string; value: string; default: string | null; kind: Kind }
interface ModEntry { id: string; name: string; settings: Setting[]; problem: string | null }

export interface ModSettingsHost {
  config(): Config
  render(): void
  notice(text: unknown, error?: boolean): void
  busy(): boolean
}

/** From this many settings on there is a field to find one. */
const MANY = 12
/** A slider with more steps than this cannot be set exactly. */
const SLIDER_STEPS = 1000

function tx(source: string, ...args: (string | number)[]): string {
  return esc(t(source, ...args))
}

function sliderStep(kind: Extract<Kind, { type: 'number' }>, value: string): number | undefined {
  if (kind.min === null || kind.max === null) return undefined
  const whole = [kind.min, kind.max, Number(value)].every(Number.isInteger)
  const step = kind.step ?? (whole ? 1 : (kind.max - kind.min) / 100)
  return (kind.max - kind.min) / step <= SLIDER_STEPS ? step : undefined
}

const fill = (kind: Extract<Kind, { type: 'number' }>, value: string) =>
  `${Math.min(100, Math.max(0, ((Number(value) - kind.min!) / (kind.max! - kind.min!)) * 100))}%`

export class ModSettings {
  mods: ModEntry[] | undefined
  private id = ''
  private find = ''
  private loading = false

  constructor(private host: ModSettingsHost) {}

  private current(): ModEntry | undefined {
    return this.mods?.find(m => m.id === this.id) ?? this.mods?.[0]
  }

  async refresh(): Promise<void> {
    if (this.loading) return
    this.loading = true
    try {
      this.mods = await invoke<ModEntry[]>('mod_settings_view', { config: this.host.config() })
    } catch (error) {
      this.mods ??= []
      this.host.notice(error, true)
    } finally {
      this.loading = false
      this.host.render()
    }
  }

  choose(id: string): void {
    if (id !== this.id) this.find = ''
    this.id = id
    this.host.render()
  }

  /** The mod before or after this one; the last is followed by the first. */
  step(by: 1 | -1): void {
    const mods = this.mods ?? []
    if (mods.length < 2) return
    const at = mods.indexOf(this.current()!)
    this.choose(mods[(at + by + mods.length) % mods.length].id)
    document.getElementById(by > 0 ? 'mod-settings-next' : 'mod-settings-previous')?.focus()
  }

  async openFolder(): Promise<void> {
    try {
      await invoke('mod_settings_open_folder', { config: this.host.config(), id: this.current()?.id ?? null })
    } catch (error) {
      this.host.notice(error, true)
    }
  }

  /** Writes what a control was set to; the control goes back if the mod's file does not take it. */
  async changed(control: HTMLInputElement | HTMLSelectElement): Promise<void> {
    const mod = this.current()
    const setting = mod?.settings[Number(control.dataset.modSetting)]
    if (!mod || !setting) return
    const value = setting.kind.type === 'toggle'
      ? (control as HTMLInputElement).checked ? setting.kind.on : setting.kind.off
      : control.value.trim()
    await this.save(mod, setting, value)
  }

  async reset(index: number): Promise<void> {
    const mod = this.current()
    const setting = mod?.settings[index]
    if (mod && setting?.default != null) await this.save(mod, setting, setting.default, true)
  }

  private async save(mod: ModEntry, setting: Setting, value: string, draw = false): Promise<void> {
    if (value === setting.value) return
    try {
      await invoke('mod_settings_set', { config: this.host.config(), id: mod.id, section: setting.section, key: setting.key, value })
      setting.value = value
      if (draw || setting.default !== null) this.host.render()
    } catch (error) {
      this.host.notice(error, true)
      await this.refresh()
    }
  }

  /** While a slider moves: its number beside it. */
  sliding(slider: HTMLInputElement): void {
    const kind = this.current()?.settings[Number(slider.dataset.modSetting)]?.kind
    if (kind?.type !== 'number' || slider.type !== 'range') return
    slider.style.setProperty('--fill', fill(kind, slider.value))
    const number = slider.parentElement?.querySelector('.slider-readout')
    if (number) number.textContent = slider.value
  }

  search(text: string): void {
    this.find = text
    this.filter()
  }

  /** Hides what does not fit the search; the page itself stays as it is. */
  filter(): void {
    const words = this.find.toLowerCase().split(/\s+/).filter(Boolean)
    let any = false
    for (const part of document.querySelectorAll<HTMLElement>('.mod-settings-part')) {
      let here = false
      for (const row of part.querySelectorAll<HTMLElement>('.setting-row')) {
        const setting = this.current()?.settings[Number(row.dataset.index)]
        const text = setting ? `${setting.section} ${setting.key} ${setting.label} ${setting.detail}`.toLowerCase() : ''
        row.hidden = !words.every(w => text.includes(w))
        here ||= !row.hidden
      }
      part.hidden = !here
      any ||= here
    }
    const none = document.getElementById('mod-settings-none')
    if (none) none.hidden = any
  }

  private control(s: Setting, index: number): string {
    const attrs = `id="mod-setting-${index}" data-mod-setting="${index}"`
    if (s.kind.type === 'toggle') {
      return `<span class="switch"><input type="checkbox" role="switch" ${attrs}${s.value === s.kind.on ? ' checked' : ''}><span class="switch-track" aria-hidden="true"></span></span>`
    }
    if (s.kind.type === 'choice') {
      const known = s.kind.options.some(o => o.value === s.value)
      const options = (known ? s.kind.options : [{ value: s.value, label: s.value }, ...s.kind.options])
        .map(o => `<option value="${esc(o.value)}"${o.value === s.value ? ' selected' : ''}>${esc(o.label || o.value)}</option>`).join('')
      return `<div class="select-wrap"><select class="select-native" ${attrs}>${options}</select><span class="select-chevron">${icons.chevron}</span></div>`
    }
    if (s.kind.type === 'number') {
      const step = sliderStep(s.kind, s.value)
      if (step !== undefined) {
        return `<div class="slider-control"><input type="range" class="slider-input" ${attrs} min="${s.kind.min}" max="${s.kind.max}" step="${step}" value="${esc(s.value)}" style="--fill:${fill(s.kind, s.value)}"><span class="slider-readout">${esc(s.value)}</span></div>`
      }
      const limits = `${s.kind.min === null ? '' : ` min="${s.kind.min}"`}${s.kind.max === null ? '' : ` max="${s.kind.max}"`}`
      return `<input type="number" class="input" ${attrs}${limits} step="${s.kind.step ?? 'any'}" value="${esc(s.value)}">`
    }
    return `<input type="text" class="input" ${attrs} maxlength="1000" spellcheck="false" autocomplete="off" dir="auto" value="${esc(s.value)}">`
  }

  private row(s: Setting, index: number): string {
    // A long comment shows its first lines, and the rest at a click.
    const detail = !s.detail ? ''
      : s.detail.length > 170 ? `<details class="setting-desc mod-setting-long"><summary><bdi>${esc(s.detail)}</bdi></summary></details>`
      : `<p class="setting-desc"><bdi>${esc(s.detail)}</bdi></p>`
    const wide = s.kind.type === 'text' || s.kind.type === 'choice' || (s.kind.type === 'number' && sliderStep(s.kind, s.value) === undefined)
    const reset = s.default !== null && s.default !== s.value
      ? `<button type="button" class="btn sm icon-only ghost revert-btn" data-action="mod-settings-reset" data-index="${index}" title="${tx('Reset {0}', s.label)}" aria-label="${tx('Reset {0}', s.label)}">${icons.revert}</button>` : ''
    return `
      <div class="setting-row" data-index="${index}">
        <div class="setting-info">
          <div class="setting-label-row"><label class="setting-label" for="mod-setting-${index}" title="${esc(s.key)}"><bdi>${esc(s.label)}</bdi></label></div>
          ${detail}
        </div>
        <div class="setting-control-cell${wide ? ' wide' : ''}">${reset}${this.control(s, index)}</div>
      </div>`
  }

  render(): string {
    const mods = this.mods
    if (!mods) return `<div class="empty-state">${tx('Loading mod settings…')}</div>`
    const mod = this.current()
    const folder = `<button type="button" class="btn sm" data-action="mod-settings-folder">${icons.folder}<span>${tx('Open folder')}</span></button>`
    if (!mod) {
      return `<div class="empty-state"><p>${tx('No installed mod has settings here yet. Mods that keep them in an .ini file show up by themselves.')}</p>${folder}</div>`
    }
    const arrow = (way: 'previous' | 'next', label: string) =>
      `<button type="button" class="btn icon-only mod-settings-arrow is-${way}" id="mod-settings-${way}" data-action="mod-settings-${way}" title="${esc(label)}" aria-label="${esc(label)}"${mods.length < 2 ? ' disabled' : ''}>${icons.chevron}</button>`
    const sections = [...new Set(mod.settings.map(s => s.section))]
    const parts = sections.map(section => `
      <section class="mod-settings-part">
        ${section && sections.length > 1 ? `<h3 class="adv-section-title"><bdi>${esc(section)}</bdi></h3>` : ''}
        <div class="flat-rows">${mod.settings.map((s, i) => s.section === section ? this.row(s, i) : '').join('')}</div>
      </section>`).join('')
    return `
      <div class="runtimes-stack">
        <nav class="mod-settings-nav" id="mod-settings-nav" aria-label="${tx('Choose a mod')}">
          ${arrow('previous', t('Previous mod'))}
          <div class="mod-settings-name">
            <div class="select-wrap">
              <select class="select-native" id="mod-settings-mod" aria-label="${tx('Choose a mod')}">${mods.map(m =>
                `<option value="${esc(m.id)}"${m === mod ? ' selected' : ''}>${esc(m.name)}</option>`).join('')}</select>
              <span class="select-chevron">${icons.chevron}</span>
            </div>
            <p class="runtime-detail">${tx('{0} of {1}', mods.indexOf(mod) + 1, mods.length)} · <bdi dir="ltr" class="mod-path">${esc(mod.id)}</bdi></p>
          </div>
          ${arrow('next', t('Next mod'))}
        </nav>
        <div class="mod-settings-head">
          <p class="runtime-detail">${this.host.busy()
            ? tx('The game is running. Most mods take a change when it starts the next time.')
            : tx('Changes are saved at once in the mod\'s own file.')}</p>
          ${mod.settings.length >= MANY ? `<input class="input" type="search" id="mod-settings-find" spellcheck="false" autocomplete="off" placeholder="${tx('Find a setting…')}" aria-label="${tx('Find a setting…')}" value="${esc(this.find)}">` : ''}
          ${folder}
        </div>
        ${mod.problem ? `<div class="notice error"><div class="notice-body">${esc(t(mod.problem))}</div></div>` : ''}
        ${parts}
        <div class="empty-state" id="mod-settings-none" hidden>${tx('No setting fits this search.')}</div>
      </div>`
  }
}
