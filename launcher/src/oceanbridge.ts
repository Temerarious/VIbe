// Tools > OceanBridge: installs OceanBridge from the store when absent, or
// edits its main settings and customization options when installed.
// OceanBridge itself does not depend on the VIbe folder and defaults to its
// own standalone window when launched outside VIbe.
import { invoke } from '@tauri-apps/api/core'
import { icons } from './controls'
import { t } from './i18n'
import { esc } from './ui'
import type { Config } from './types'

type SettingKind =
  | { type: 'toggle'; on: string; off: string }
  | { type: 'number'; min: number | null; max: number | null; step: number | null }

interface SettingItem {
  file: string
  group: string
  section: string
  key: string
  label: string
  detail: string
  value: string
  default: string
  kind: SettingKind
}

interface ManifestSummary {
  status: string
  version: string
  builtAt: string
}

interface OceanBridgeView {
  installed: boolean
  folder: string | null
  builderAvailable: boolean
  manifest: ManifestSummary | null
  settings: SettingItem[]
}

export interface OceanBridgeHost {
  config(): Config
  render(): void
  notice(text: unknown, error?: boolean): void
  busy(): boolean
  install(id: string): Promise<void>
  installing(): boolean
}

const SLIDER_STEPS = 1000

function tx(source: string, ...args: (string | number)[]): string {
  return esc(t(source, ...args))
}

function sliderStep(kind: Extract<SettingKind, { type: 'number' }>, value: string): number | undefined {
  if (kind.min === null || kind.max === null) return undefined
  const whole = [kind.min, kind.max, Number(value)].every(Number.isInteger)
  const step = kind.step ?? (whole ? 1 : (kind.max - kind.min) / 100)
  return (kind.max - kind.min) / step <= SLIDER_STEPS ? step : undefined
}

const fill = (kind: Extract<SettingKind, { type: 'number' }>, value: string) =>
  `${Math.min(100, Math.max(0, ((Number(value) - kind.min!) / (kind.max! - kind.min!)) * 100))}%`

export class OceanBridge {
  view: OceanBridgeView | undefined
  private loading = false

  constructor(private host: OceanBridgeHost) {}

  async refresh(): Promise<void> {
    if (this.loading) return
    this.loading = true
    try {
      this.view = await invoke<OceanBridgeView>('oceanbridge_view', { config: this.host.config() })
    } catch (error) {
      this.host.notice(error, true)
    } finally {
      this.loading = false
      this.host.render()
    }
  }

  async install(): Promise<void> {
    await this.host.install('oceanbridge')
    await this.refresh()
  }

  async openFolder(): Promise<void> {
    try {
      await invoke('oceanbridge_open_folder', { config: this.host.config() })
    } catch (error) {
      this.host.notice(error, true)
    }
  }

  async launchBuilder(): Promise<void> {
    try {
      await invoke('oceanbridge_launch_builder', { config: this.host.config() })
    } catch (error) {
      this.host.notice(error, true)
    }
  }

  async changed(control: HTMLInputElement): Promise<void> {
    const setting = this.view?.settings[Number(control.dataset.oceanbridgeSetting)]
    if (!setting) return
    const value = setting.kind.type === 'toggle'
      ? (control.checked ? setting.kind.on : setting.kind.off)
      : control.value.trim()
    await this.save(setting, value)
  }

  async reset(index: number): Promise<void> {
    const setting = this.view?.settings[index]
    if (setting) await this.save(setting, setting.default, true)
  }

  private async save(setting: SettingItem, value: string, draw = false): Promise<void> {
    if (value === setting.value) return
    try {
      await invoke('oceanbridge_set', {
        config: this.host.config(),
        file: setting.file,
        section: setting.section,
        key: setting.key,
        value,
      })
      setting.value = value
      if (draw || setting.default !== null) this.host.render()
    } catch (error) {
      this.host.notice(error, true)
      await this.refresh()
    }
  }

  sliding(slider: HTMLInputElement): void {
    const kind = this.view?.settings[Number(slider.dataset.oceanbridgeSetting)]?.kind
    if (kind?.type !== 'number' || slider.type !== 'range') return
    slider.style.setProperty('--fill', fill(kind, slider.value))
    const readout = slider.parentElement?.querySelector('.slider-readout')
    if (readout) readout.textContent = slider.value
  }

  private control(s: SettingItem, index: number): string {
    const attrs = `id="oceanbridge-setting-${index}" data-oceanbridge-setting="${index}"`
    if (s.kind.type === 'toggle') {
      return `<span class="switch"><input type="checkbox" role="switch" ${attrs}${s.value === s.kind.on ? ' checked' : ''}><span class="switch-track" aria-hidden="true"></span></span>`
    }
    const step = sliderStep(s.kind, s.value)
    if (step !== undefined) {
      return `<div class="slider-control"><input type="range" class="slider-input" ${attrs} min="${s.kind.min}" max="${s.kind.max}" step="${step}" value="${esc(s.value)}" style="--fill:${fill(s.kind, s.value)}"><span class="slider-readout">${esc(s.value)}</span></div>`
    }
    const limits = `${s.kind.min === null ? '' : ` min="${s.kind.min}"`}${s.kind.max === null ? '' : ` max="${s.kind.max}"`}`
    return `<input type="number" class="input" ${attrs}${limits} step="${s.kind.step ?? 'any'}" value="${esc(s.value)}">`
  }

  private row(s: SettingItem, index: number): string {
    const wide = s.kind.type === 'number' && sliderStep(s.kind, s.value) === undefined
    const reset = s.default !== s.value
      ? `<button type="button" class="btn sm icon-only ghost revert-btn" data-action="oceanbridge-reset" data-index="${index}" title="${tx('Reset {0}', s.label)}" aria-label="${tx('Reset {0}', s.label)}">${icons.revert}</button>`
      : ''
    return `
      <div class="setting-row" data-index="${index}">
        <div class="setting-info">
          <div class="setting-label-row"><label class="setting-label" for="oceanbridge-setting-${index}" title="${esc(s.key)}"><bdi>${esc(s.label)}</bdi></label></div>
          <p class="setting-desc"><bdi>${esc(s.detail)}</bdi></p>
        </div>
        <div class="setting-control-cell${wide ? ' wide' : ''}">${reset}${this.control(s, index)}</div>
      </div>`
  }

  render(): string {
    const view = this.view
    const busy = this.host.busy() || this.host.installing()
    if (!view?.installed) {
      return `
        <div class="runtimes-stack">
          <section class="runtimes-header-bar">
            <div class="runtimes-summary">
              <div class="runtimes-summary-top"><h2 class="card-title">OceanBridge</h2></div>
              <p class="runtime-detail">${tx('Expands the world with an ocean highway bridge and an optional connected island built locally from your own copy of the predecessor title. Runs in its own window when used outside VIbe.')}</p>
              ${this.host.busy() ? `<p class="runtime-detail setup-tag-warn">${tx('Close the game to install mods.')}</p>` : ''}
            </div>
            <div class="runtimes-top-actions">
              <button type="button" class="btn primary" data-action="oceanbridge-install"${busy || !view ? ' disabled' : ''}>${icons.download}<span>${tx('Install OceanBridge')}</span></button>
            </div>
          </section>
        </div>`
    }

    const groups = [...new Set(view.settings.map(s => s.group))]
    const parts = groups.map(group => `
      <section class="mod-settings-part">
        <h3 class="adv-section-title"><bdi>${esc(group)}</bdi></h3>
        <div class="flat-rows">${view.settings.map((s, i) => s.group === group ? this.row(s, i) : '').join('')}</div>
      </section>`).join('')

    const pill = view.manifest?.status
      ? `<span class="readiness-pill"><span class="dot ok"></span><span>${esc(view.manifest.version ? `${view.manifest.status} · ${view.manifest.version}` : view.manifest.status)}</span></span>`
      : ''

    return `
      <div class="runtimes-stack">
        <section class="runtimes-header-bar">
          <div class="runtimes-summary">
            <div class="runtimes-summary-top">
              <h2 class="card-title">OceanBridge</h2>
              ${pill}
            </div>
            <p class="runtime-detail">${this.host.busy()
              ? tx('The game is running. Most mods take a change when it starts the next time.')
              : tx('Changes are saved at once in the mod\'s own file.')}</p>
          </div>
          <div class="runtimes-top-actions">
            <button type="button" class="btn sm" data-action="oceanbridge-folder">${icons.folder}<span>${tx('Open folder')}</span></button>
            ${view.builderAvailable
              ? `<button type="button" class="btn primary" data-action="oceanbridge-builder">${icons.play}<span>${tx('Open Builder')}</span></button>`
              : ''}
          </div>
        </section>
        ${parts}
      </div>`
  }
}
