// The Tools section: Profiles (offline players, each with its own saves and
// settings), Save Garage (NotHGM's save editor) and VIbe Music (the player's
// podcasts and radio stations), both shown in webviews of their own over their
// tabs, VIbeStation (station.ts) and Saves (saves from another build). The page's state lives here;
// main.ts renders it in its pane and passes it the clicks.
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { open } from '@tauri-apps/plugin-dialog'
import { icons } from './controls'
import { getLanguage, t } from './i18n'
import { esc } from './ui'
import { vibeIcons } from './vibeIcons'
import type { Config } from './types'

export type ToolsView = 'profiles' | 'saveGarage' | 'music' | 'station' | 'saves' | 'modSettings' | 'oceanBridge'

export interface ProfileView {
  id: string
  name: string
  description: string
  picture: string | null
  dataDir: string
  savesBytes: number
  lastSaved: number
  created: number
  active: boolean
  first: boolean
}

export interface ProfilesView { profiles: ProfileView[]; active: string; folder: string }
interface ProfilesChange { view: ProfilesView; config: Config; message: string }
interface ProfileEdit {
  name: string
  description: string
  picture: string | null
  removePicture: boolean
  copySettingsFrom: string | null
}

export interface SaveGarageState {
  installed: string | null
  folder: string
  url: string | null
  port: number | null
  dataDir: string | null
  page: string
  window: boolean
}
interface MusicState { installed: boolean; url: string | null; port: number | null; window: boolean }
interface SaveGarageProgress { stage: string; bytes: number; total: number }

/** What the Tools section needs from the rest of the page. */
export interface ToolsHost {
  config(): Config
  /** The profile's data folder and name became the launcher's (already saved). */
  adoptProfile(config: Config): void
  render(): void
  notice(text: unknown, error?: boolean): void
  /** The page's zoom: CSS pixels to the window's logical pixels. */
  zoom(): number
  /** Whether Tools is on screen. */
  showing(): boolean
  /** The game (or another VIbe process) is running. */
  busy(): boolean
  flush(): Promise<void>
  /** Installs a mod of VIbe's own from the store. */
  install(id: string): Promise<void>
  /** The store is installing something. */
  installing(): boolean
  formatBytes(bytes: number): string
  app(): HTMLElement
}

const NAME_MAX = 24
const DESCRIPTION_MAX = 240

function tx(source: string, ...args: (string | number)[]): string {
  return esc(t(source, ...args))
}

function initials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean)
  const letters = parts.length > 1 ? [parts[0], parts[parts.length - 1]] : parts
  return letters.map(part => [...part][0] ?? '').join('').toUpperCase() || '?'
}

export function avatar(profile: Pick<ProfileView, 'name' | 'picture'>, size: 'sm' | 'lg' = 'lg'): string {
  return profile.picture
    ? `<img class="profile-avatar ${size}" src="${esc(profile.picture)}" alt="">`
    : `<span class="profile-avatar ${size}" aria-hidden="true">${esc(initials(profile.name))}</span>`
}

export class Tools {
  view: ToolsView = 'profiles'
  profiles: ProfilesView | undefined
  profilesLoading = false
  profilesBusy = false
  saveGarage: SaveGarageState | undefined
  sgBusy: 'install' | 'start' | 'stop' | null = null
  sgProgress: SaveGarageProgress | undefined
  sgLatest: { version: string; size: number } | null | undefined
  music: MusicState | undefined
  private musicBusy = false
  private musicFailed = false
  private lastBounds: Record<string, string> = {}
  private frameObserver: ResizeObserver | undefined
  private observedFrame: Element | null = null
  private syncQueued = false
  private syncing = false
  private syncAgain = false

  constructor(private host: ToolsHost) {
    void listen<SaveGarageProgress>('save-garage-progress', event => {
      this.sgProgress = event.payload
      this.drawProgress()
    })
    void listen('save-garage-status', () => void this.refreshSaveGarage())
    void listen('music-status', () => void this.refreshMusic())
    void listen<{ path: string | null; success: boolean }>('save-garage-download', event => {
      const { path, success } = event.payload
      if (success && path) host.notice(t('Save Garage saved {0}', path))
      else if (!success) host.notice(t('Save Garage could not save the file.'), true)
    })
    // The page's webview sits above the launcher's: it steps aside for the
    // launcher's own dialogs and drawers, and follows the page's layout.
    new MutationObserver(() => this.queueSync()).observe(document.body, {
      subtree: true, childList: true, attributes: true, attributeFilter: ['open', 'aria-hidden', 'hidden'],
    })
    window.addEventListener('resize', () => this.queueSync())
    document.addEventListener('scroll', () => this.queueSync(), true)
  }

  /** The profile the game starts as. */
  activeProfile(): ProfileView | undefined {
    return this.profiles?.profiles.find(p => p.active)
  }

  async open(view: ToolsView = this.view): Promise<void> {
    this.view = view
    await Promise.all([this.refreshProfiles(), this.refreshSaveGarage(), view === 'music' ? this.openMusic() : undefined])
  }

  // -------------------------------------------------------------------------
  // Profiles

  async refreshProfiles(): Promise<void> {
    this.profilesLoading = true
    try {
      this.apply(await invoke<ProfilesChange>('profiles_view', { config: this.host.config() }), false)
    } catch (error) {
      this.host.notice(error, true)
    } finally {
      this.profilesLoading = false
      this.host.render()
    }
  }

  private apply(change: ProfilesChange, say = true): void {
    this.profiles = change.view
    const now = this.host.config()
    if (change.config.paths.dataDir !== now.paths.dataDir
      || change.config.profile?.id !== now.profile?.id
      || change.config.profile?.name !== now.profile?.name) {
      this.host.adoptProfile(change.config)
    }
    if (say && change.message) this.host.notice(change.message)
  }

  private async change(command: string, args: Record<string, unknown>): Promise<void> {
    if (this.profilesBusy) return
    this.profilesBusy = true
    this.host.render()
    try {
      await this.host.flush()
      this.apply(await invoke<ProfilesChange>(command, { config: this.host.config(), ...args }))
    } catch (error) {
      this.host.notice(error, true)
    } finally {
      this.profilesBusy = false
      this.host.render()
    }
  }

  async newProfile(): Promise<void> {
    const edit = await this.profileDialog()
    if (edit) await this.change('profile_create', { edit })
  }

  async editProfile(id: string): Promise<void> {
    const profile = this.profiles?.profiles.find(p => p.id === id)
    if (!profile) return
    const edit = await this.profileDialog(profile)
    if (edit) await this.change('profile_update', { id, edit })
  }

  async selectProfile(id: string): Promise<void> {
    const profile = this.profiles?.profiles.find(p => p.id === id)
    if (!profile || profile.active) return
    if (this.host.busy()) {
      this.host.notice(t('Close the game before you switch profiles.'), true)
      return
    }
    await this.change('profile_select', { id })
    void this.refreshSaveGarage()
  }

  async deleteProfile(id: string): Promise<void> {
    const profile = this.profiles?.profiles.find(p => p.id === id)
    if (!profile || profile.first || profile.active) return
    const yes = await this.confirm(
      t('Delete {0}?', profile.name),
      t('This deletes the profile and its data folder: its saves and its settings. It cannot be undone.'),
      t('Delete profile'),
    )
    if (yes) await this.change('profile_delete', { id })
  }

  // -------------------------------------------------------------------------
  // Save Garage

  async refreshSaveGarage(): Promise<void> {
    try {
      this.saveGarage = await invoke<SaveGarageState>('save_garage_status')
    } catch (error) {
      this.host.notice(error, true)
    }
    this.host.render()
    this.queueSync()
  }

  running(): boolean {
    return Boolean(this.saveGarage?.url)
  }

  async checkLatest(): Promise<void> {
    this.sgLatest = undefined
    this.host.render()
    try {
      this.sgLatest = await invoke<{ version: string; size: number }>('save_garage_latest')
    } catch (error) {
      this.sgLatest = null
      this.host.notice(error, true)
    }
    this.host.render()
  }

  async installSaveGarage(): Promise<void> {
    if (this.sgBusy) return
    this.sgBusy = 'install'
    this.sgProgress = undefined
    this.host.render()
    try {
      this.host.notice(await invoke<string>('save_garage_install'))
      this.sgLatest = undefined
    } catch (error) {
      this.host.notice(error, true)
    } finally {
      this.sgBusy = null
      this.sgProgress = undefined
      await this.refreshSaveGarage()
    }
  }

  async startSaveGarage(): Promise<void> {
    if (this.sgBusy) return
    if (this.host.busy()) {
      this.host.notice(t('Close the game before you open Save Garage, so the two never write a save at once.'), true)
      return
    }
    this.sgBusy = 'start'
    this.host.render()
    try {
      await this.host.flush()
      this.saveGarage = await invoke<SaveGarageState>('save_garage_start', { config: this.host.config() })
    } catch (error) {
      this.host.notice(error, true)
    } finally {
      this.sgBusy = null
      this.host.render()
      this.queueSync()
    }
  }

  async stopSaveGarage(): Promise<void> {
    if (this.sgBusy) return
    this.sgBusy = 'stop'
    this.host.render()
    try {
      this.saveGarage = await invoke<SaveGarageState>('save_garage_stop')
    } catch (error) {
      this.host.notice(error, true)
    } finally {
      this.sgBusy = null
      delete this.lastBounds.save_garage_view
      this.host.render()
    }
  }

  async popOut(): Promise<void> {
    try {
      await invoke('save_garage_window')
      delete this.lastBounds.save_garage_view
    } catch (error) {
      this.host.notice(error, true)
    }
    await this.refreshSaveGarage()
  }

  async openFolder(): Promise<void> {
    try {
      await invoke('save_garage_open_folder')
    } catch (error) {
      this.host.notice(error, true)
    }
  }

  // -------------------------------------------------------------------------
  // VIbe Music

  async refreshMusic(): Promise<void> {
    try {
      this.music = await invoke<MusicState>('music_status', { config: this.host.config() })
    } catch (error) {
      this.host.notice(error, true)
    }
    if (!this.music?.url) delete this.lastBounds.music_view
    this.host.render()
    this.queueSync()
  }

  /** The tab was opened: its page comes up by itself. */
  async openMusic(): Promise<void> {
    await this.refreshMusic()
    if (!this.music?.installed || this.music.url || this.musicBusy) return
    this.musicBusy = true
    this.musicFailed = false
    try {
      await this.host.flush()
      this.music = await invoke<MusicState>('music_start', { config: this.host.config() })
    } catch (error) {
      this.musicFailed = true
      this.host.notice(error, true)
    } finally {
      this.musicBusy = false
      this.host.render()
      this.queueSync()
    }
  }

  async installMusic(): Promise<void> {
    await this.host.install('vibe-music')
    await this.openMusic()
  }

  async popOutMusic(): Promise<void> {
    try {
      await invoke('music_window')
      delete this.lastBounds.music_view
    } catch (error) {
      this.host.notice(error, true)
    }
    await this.refreshMusic()
  }

  renderMusic(): string {
    const music = this.music
    if (music?.installed && !this.musicFailed) {
      return music.window
        ? `<div class="runtimes-stack sg-stack"><div class="sg-frame is-away"><p>${tx('VIbe Music is open in its own window.')}</p>
             <button type="button" class="btn sm" data-action="music-window">${tx('Show its window')}</button></div></div>`
        : `<div class="runtimes-stack sg-stack"><div class="sg-frame" id="music-frame" aria-label="VIbe Music"><p>${tx('Opening VIbe Music…')}</p></div></div>`
    }
    const busy = this.host.busy() || this.host.installing() || this.musicBusy
    return `
        <div class="runtimes-stack">
          <section class="runtimes-header-bar">
            <div class="runtimes-summary">
              <div class="runtimes-summary-top"><h2 class="card-title">VIbe Music</h2></div>
              <p class="runtime-detail">${tx('Your own podcasts and radio stations in the game, from your audio files and links.')}</p>
              ${!music?.installed && this.host.busy() ? `<p class="runtime-detail setup-tag-warn">${tx('Close the game to install mods.')}</p>` : ''}
            </div>
            <div class="runtimes-top-actions">
              ${music?.installed
                ? `<button type="button" class="btn primary" data-action="music-start"${this.musicBusy ? ' disabled' : ''}>${icons.play}<span>${tx('Open VIbe Music')}</span></button>`
                : `<button type="button" class="btn primary" data-action="music-install"${busy || !music ? ' disabled' : ''}>${icons.download}<span>${tx('Install VIbe Music')}</span></button>`}
            </div>
          </section>
        </div>`
  }

  /** Before Play: Save Garage closes first, if the player agrees. */
  async beforePlay(): Promise<boolean> {
    if (!this.running()) return true
    const yes = await this.confirm(
      t('Close Save Garage and play?'),
      t('Save Garage and the game must not write a save at the same time. Save Garage closes first; finish any edit you have open in it.'),
      t('Close and play'),
      false,
    )
    if (!yes) return false
    await this.stopSaveGarage()
    return !this.running()
  }

  /** Places the page's webview over its frame in the tab, or hides it. */
  queueSync(): void {
    if (this.syncQueued) return
    this.syncQueued = true
    requestAnimationFrame(() => {
      this.syncQueued = false
      // One at a time: a page that is still being made must not be made twice.
      if (this.syncing) { this.syncAgain = true; return }
      this.syncing = true
      void this.sync().finally(() => {
        this.syncing = false
        if (this.syncAgain) this.queueSync()
        this.syncAgain = false
      })
    })
  }

  private async sync(): Promise<void> {
    const frame = document.getElementById('sg-frame') ?? document.getElementById('music-frame')
    if (frame !== this.observedFrame) {
      this.frameObserver?.disconnect()
      this.observedFrame = frame
      if (frame) {
        this.frameObserver ??= new ResizeObserver(() => this.queueSync())
        this.frameObserver.observe(frame)
      }
    }
    const covered = document.querySelector('dialog[open], .palette-drawer[aria-hidden="false"]')
    let bounds: { x: number; y: number; width: number; height: number } | null = null
    const page = frame?.id === 'sg-frame' ? this.saveGarage : this.music
    if (frame && !covered && this.host.showing() && page?.url && !page.window) {
      // The frame fills the page from where it starts to the bottom of the
      // part that scrolls, above the Play bar.
      const area = document.getElementById('canvas')?.getBoundingClientRect()
      const bottom = Math.min(area?.bottom ?? window.innerHeight, window.innerHeight)
      const top = frame.getBoundingClientRect().top + (document.getElementById('canvas')?.scrollTop ?? 0)
      frame.style.height = Math.max(320, bottom - top - 16) + 'px'
      const rect = frame.getBoundingClientRect()
      const zoom = this.host.zoom() || 1
      const visibleTop = Math.max(rect.top, area?.top ?? 0, 0)
      const visibleBottom = Math.min(rect.bottom, bottom)
      if (visibleBottom - visibleTop > 40 && rect.width > 40) {
        bounds = {
          x: Math.round(rect.left * zoom),
          y: Math.round(visibleTop * zoom),
          width: Math.round(rect.width * zoom),
          height: Math.round((visibleBottom - visibleTop) * zoom),
        }
      }
    }
    // One page is shown at most; the other one hides.
    const music = frame?.id === 'music-frame'
    await this.place('save_garage_view', music ? null : bounds)
    await this.place('music_view', music ? bounds : null)
  }

  private async place(command: string, bounds: object | null): Promise<void> {
    const key = JSON.stringify(bounds)
    if (key === (this.lastBounds[command] ?? 'null')) return
    this.lastBounds[command] = key
    try {
      await invoke(command, { bounds })
    } catch (error) {
      delete this.lastBounds[command]
      if (bounds) this.host.notice(error, true)
    }
  }

  /** The page left the tab: the webview hides. */
  hide(): void {
    this.queueSync()
  }

  private drawProgress(): void {
    const bar = document.getElementById('sg-progress')
    if (bar) bar.innerHTML = this.progressText()
  }

  private progressText(): string {
    const p = this.sgProgress
    if (!p) return tx('Contacting GitHub…')
    if (p.stage === 'check') return tx('Reading the published checksums…')
    if (p.stage === 'download') {
      const pct = p.total ? Math.round((p.bytes / p.total) * 100) : 0
      return tx('Downloading Save Garage · {0}%', pct)
    }
    if (p.stage === 'unpack') return tx('Unpacking · {0} of {1} files', p.bytes, p.total)
    return tx('Finishing…')
  }

  // -------------------------------------------------------------------------
  // Rendering

  renderTabs(): string {
    const tab = (view: ToolsView, label: string) =>
      `<button type="button" class="underline-tab" role="tab" id="tools-${view}" data-tools-view="${view}" aria-selected="${this.view === view}">${esc(label)}</button>`
    return `
        <div class="underline-tabs" role="tablist" aria-label="${tx('Tools')}">
          ${tab('profiles', t('Profiles'))}
          ${tab('saveGarage', t('Save Garage'))}
          ${tab('saves', t('Saves'))}
          ${tab('modSettings', t('Mod Settings'))}
          ${tab('oceanBridge', 'OceanBridge')}
          ${tab('music', 'VIbe Music')}
          ${tab('station', 'VIbeStation')}
        </div>`
  }

  renderProfiles(): string {
    const list = this.profiles?.profiles ?? []
    const busy = this.profilesBusy
    const gameRunning = this.host.busy()
    const rows = list.length
      ? list.map(p => {
          const saved = p.lastSaved
            ? t('Saves {0} · last saved {1}', this.host.formatBytes(p.savesBytes), new Date(p.lastSaved * 1000).toLocaleString(getLanguage()))
            : t('No saves yet')
          return `
            <article class="runtime-row profile-row${p.active ? ' is-active' : ''}">
              <div class="profile-main">
                ${avatar(p)}
                <div class="runtime-info">
                  <div class="runtime-title-line">
                    <h2 class="runtime-title"><bdi>${esc(p.name)}</bdi></h2>
                    ${p.active ? `<span class="runtime-tag setup-tag-ok">${tx('Starts the game')}</span>` : ''}
                    <span class="runtime-tag">${tx('Offline · no Store access')}</span>
                  </div>
                  ${p.description ? `<p class="runtime-detail profile-description"><bdi>${esc(p.description)}</bdi></p>` : ''}
                  <p class="runtime-detail">${esc(saved)}</p>
                  <p class="runtime-detail"><bdi dir="ltr" class="mod-path">${esc(p.dataDir)}</bdi></p>
                </div>
              </div>
              <div class="runtime-actions" role="group" aria-label="${esc(p.name)}">
                ${p.active ? '' : `<button type="button" class="btn sm primary" data-action="profile-select" data-profile="${esc(p.id)}"${busy || gameRunning ? ' disabled' : ''}>${icons.play}<span>${tx('Play as this profile')}</span></button>`}
                <button type="button" class="btn sm" data-action="profile-edit" data-profile="${esc(p.id)}"${busy ? ' disabled' : ''}>${tx('Edit')}</button>
                ${p.first || p.active ? '' : `<button type="button" class="btn sm danger" data-action="profile-delete" data-profile="${esc(p.id)}"${busy ? ' disabled' : ''}>${tx('Delete')}</button>`}
              </div>
            </article>`
        }).join('')
      : `<div class="empty-state">${this.profilesLoading ? tx('Loading profiles…') : tx('Choose the save data folder in Settings > Game & Paths first.')}</div>`
    return `
      <div class="runtimes-stack">
        <section class="runtimes-header-bar">
          <div class="runtimes-summary">
            <div class="runtimes-summary-top">
              <h2 class="card-title">${tx('Profiles')}</h2>
            </div>
            <p class="runtime-detail">${tx('Each profile is an offline player with its own saves and settings, like the launcher\'s own account: no Xbox network and no Store access. Shaders and pipelines are shared, so every profile loads as fast.')}</p>
          </div>
          <div class="runtimes-top-actions">
            <button type="button" class="btn primary" data-action="profile-new"${busy || !list.length ? ' disabled' : ''}>${vibeIcons.profile}<span>${tx('New profile')}</span></button>
          </div>
        </section>
        <section class="card" aria-label="${tx('Profiles')}">${rows}</section>
      </div>`
  }

  renderSaveGarage(): string {
    const sg = this.saveGarage
    const active = this.activeProfile()
    const name = active?.name ?? this.host.config().profile?.name ?? t('Player')
    const credit = `<p class="runtime-detail">${tx('Save Garage is made by NotHGM and CoreyLyu76 (GPL-3.0). The launcher downloads its Windows build from GitHub, checks it against the release\'s published checksums and runs it on this PC only.')}
      <button type="button" class="btn-link" data-action="sg-page">${tx('Project page')}</button></p>`
    if (this.sgBusy === 'install') {
      return `
        <div class="runtimes-stack">
          <section class="runtimes-header-bar">
            <div class="runtimes-summary">
              <div class="runtimes-summary-top"><h2 class="card-title">${tx('Save Garage')}</h2></div>
              <p class="runtime-detail" id="sg-progress" role="status">${this.progressText()}</p>
            </div>
          </section>
        </div>`
    }
    if (!sg?.installed) {
      const size = this.sgLatest ? ' · ' + this.host.formatBytes(this.sgLatest.size) : ''
      return `
        <div class="runtimes-stack">
          <section class="runtimes-header-bar">
            <div class="runtimes-summary">
              <div class="runtimes-summary-top"><h2 class="card-title">${tx('Save Garage')}</h2></div>
              <p class="runtime-detail">${tx('A save editor for your story saves: money, guns, cars, clothes, stats and more, and importing or exporting saves. It backs a save up before it writes it. Its authors mark saves in the format VIbe keeps as experimental.')}</p>
              ${credit}
            </div>
            <div class="runtimes-top-actions">
              <button type="button" class="btn primary" data-action="sg-install"${this.sgBusy ? ' disabled' : ''}>${icons.download}<span>${tx('Install Save Garage')}${esc(size)}</span></button>
            </div>
          </section>
        </div>`
    }
    const update = this.sgLatest && this.sgLatest.version !== sg.installed
      ? `<button type="button" class="btn sm" data-action="sg-install"${this.sgBusy || this.running() ? ' disabled' : ''}>${icons.download}<span>${tx('Update to {0}', this.sgLatest.version)}</span></button>`
      : `<button type="button" class="btn sm" data-action="sg-check"${this.sgBusy ? ' disabled' : ''}>${icons.refresh}<span>${tx('Check for updates')}</span></button>`
    if (!this.running()) {
      const gameRunning = this.host.busy()
      return `
        <div class="runtimes-stack">
          <section class="runtimes-header-bar">
            <div class="runtimes-summary">
              <div class="runtimes-summary-top">
                <h2 class="card-title">${tx('Save Garage {0}', sg.installed)}</h2>
              </div>
              <p class="runtime-detail">${tx('Edits the saves of {0}, the profile the game starts as.', name)}</p>
              ${gameRunning ? `<p class="runtime-detail setup-tag-warn">${tx('Close the game to open Save Garage.')}</p>` : ''}
              ${credit}
            </div>
            <div class="runtimes-top-actions">
              ${update}
              <button type="button" class="btn sm" data-action="sg-folder">${icons.folder}<span>${tx('Open folder')}</span></button>
              <button type="button" class="btn primary" data-action="sg-start"${this.sgBusy || gameRunning ? ' disabled' : ''}>${icons.play}<span>${this.sgBusy === 'start' ? tx('Starting Save Garage…') : tx('Open Save Garage')}</span></button>
            </div>
          </section>
        </div>`
    }
    const frame = sg.window
      ? `<div class="sg-frame is-away"><p>${tx('Save Garage is open in its own window.')}</p>
           <button type="button" class="btn sm" data-action="sg-window">${tx('Show its window')}</button></div>`
      : `<div class="sg-frame" id="sg-frame" aria-label="${tx('Save Garage')}"><p>${tx('Opening Save Garage…')}</p></div>`
    return `
      <div class="runtimes-stack sg-stack">
        <section class="runtimes-header-bar sg-bar">
          <div class="runtimes-summary">
            <div class="runtimes-summary-top">
              <h2 class="card-title">${tx('Save Garage {0}', sg.installed)}</h2>
              <span class="readiness-pill"><span class="dot ok"></span><span>${tx('Editing {0}\'s saves', name)}</span></span>
            </div>
          </div>
          <div class="runtimes-top-actions">
            ${sg.window ? '' : `<button type="button" class="btn sm" data-action="sg-window">${tx('Open in its own window')}</button>`}
            <button type="button" class="btn sm" data-action="sg-stop"${this.sgBusy ? ' disabled' : ''}>${icons.stop}<span>${tx('Close Save Garage')}</span></button>
          </div>
        </section>
        ${frame}
      </div>`
  }

  // -------------------------------------------------------------------------
  // Dialogs

  confirm(title: string, body: string, yes: string, danger = true): Promise<boolean> {
    return new Promise(resolve => {
      const dialog = document.createElement('dialog')
      dialog.className = 'version-picker'
      dialog.setAttribute('aria-labelledby', 'tools-confirm-title')
      dialog.innerHTML = `
        <h2 id="tools-confirm-title">${esc(title)}</h2>
        <p>${esc(body)}</p>
        <div class="version-actions">
          <button class="btn" type="button" autofocus>${tx('Cancel')}</button>
          <button class="btn ${danger ? 'danger' : 'primary'}" type="button">${esc(yes)}</button>
        </div>`
      const [cancel, ok] = dialog.querySelectorAll('button')
      let answer = false
      cancel.onclick = () => dialog.close()
      ok.onclick = event => {
        if (event.detail > 1) return
        answer = true
        dialog.close()
      }
      dialog.onclose = () => {
        dialog.remove()
        resolve(answer)
      }
      this.host.app().append(dialog)
      dialog.showModal()
    })
  }

  private profileDialog(profile?: ProfileView): Promise<ProfileEdit | null> {
    return new Promise(resolve => {
      const others = this.profiles?.profiles ?? []
      const active = this.activeProfile()
      const dialog = document.createElement('dialog')
      dialog.className = 'version-picker profile-dialog'
      dialog.setAttribute('aria-labelledby', 'profile-dialog-title')
      const copyChoices = profile ? '' : `
          <label class="profile-field">
            <span>${tx('Start with the settings of')}</span>
            <div class="select-wrap">
              <select class="select-native" id="profile-copy">
                ${others.map(p => `<option value="${esc(p.id)}"${p.id === active?.id ? ' selected' : ''}>${esc(p.name)}</option>`).join('')}
                <option value="">${tx('VIbe\'s defaults')}</option>
              </select>
              <span class="select-chevron">${icons.chevron}</span>
            </div>
            <small>${tx('Graphics and game settings. Saves always start empty.')}</small>
          </label>`
      dialog.innerHTML = `
        <h2 id="profile-dialog-title">${profile ? tx('Edit {0}', profile.name) : tx('New profile')}</h2>
        <form method="dialog" class="profile-form">
          <div class="profile-picture-row">
            <span class="profile-picture-preview"></span>
            <small class="profile-picture-name" hidden></small>
            <div class="profile-picture-actions">
              <button class="btn sm" type="button" data-pick>${tx('Choose picture')}</button>
              <button class="btn sm ghost" type="button" data-clear>${tx('Remove picture')}</button>
            </div>
          </div>
          <label class="profile-field">
            <span>${tx('Name')}</span>
            <input class="input" id="profile-name" maxlength="${NAME_MAX}" required spellcheck="false" autocomplete="off" value="${esc(profile?.name ?? '')}">
            <small>${tx('The game shows it as your gamertag (up to 15 characters there).')}</small>
          </label>
          <label class="profile-field">
            <span>${tx('Description')}</span>
            <textarea class="input profile-textarea" id="profile-description" maxlength="${DESCRIPTION_MAX}" rows="3">${esc(profile?.description ?? '')}</textarea>
          </label>
          ${copyChoices}
          <p class="profile-error" role="alert" hidden></p>
          <div class="version-actions">
            <button class="btn" type="button" data-cancel>${tx('Cancel')}</button>
            <button class="btn primary" type="submit">${profile ? tx('Save') : tx('Create profile')}</button>
          </div>
        </form>`
      const form = dialog.querySelector('form')!
      const nameInput = dialog.querySelector<HTMLInputElement>('#profile-name')!
      const description = dialog.querySelector<HTMLTextAreaElement>('#profile-description')!
      const copy = dialog.querySelector<HTMLSelectElement>('#profile-copy')
      const preview = dialog.querySelector<HTMLElement>('.profile-picture-preview')!
      const clear = dialog.querySelector<HTMLButtonElement>('[data-clear]')!
      const error = dialog.querySelector<HTMLElement>('.profile-error')!
      const fileName = dialog.querySelector<HTMLElement>('.profile-picture-name')!
      let picture: string | null = null
      let removePicture = false
      const draw = () => {
        const shown = picture ? null : removePicture ? null : profile?.picture ?? null
        preview.innerHTML = picture
          ? `<span class="profile-avatar lg">${icons.check}</span>`
          : avatar({ name: nameInput.value || profile?.name || '?', picture: shown })
        clear.hidden = !(picture || shown)
      }
      draw()
      nameInput.oninput = () => { if (!picture) draw() }
      dialog.querySelector<HTMLButtonElement>('[data-pick]')!.onclick = async () => {
        const chosen = await open({
          title: t('Choose a profile picture'),
          multiple: false,
          directory: false,
          filters: [{ name: t('Pictures'), extensions: ['png', 'jpg', 'jpeg', 'webp', 'gif'] }],
        })
        if (typeof chosen === 'string') {
          picture = chosen
          removePicture = false
          draw()
          fileName.textContent = chosen.split(/[\\/]/).pop() ?? chosen
          fileName.hidden = false
        }
      }
      clear.onclick = () => {
        picture = null
        removePicture = true
        fileName.hidden = true
        draw()
      }
      let result: ProfileEdit | null = null
      dialog.querySelector<HTMLButtonElement>('[data-cancel]')!.onclick = () => dialog.close()
      form.onsubmit = event => {
        event.preventDefault()
        const name = nameInput.value.trim()
        if (!name) {
          error.textContent = t('Give the profile a name.')
          error.hidden = false
          nameInput.focus()
          return
        }
        const taken = others.some(p => p.id !== profile?.id && p.name.toLowerCase() === name.toLowerCase())
        if (taken) {
          error.textContent = t('Another profile is already called {0}.', name)
          error.hidden = false
          nameInput.focus()
          return
        }
        result = {
          name,
          description: description.value.trim(),
          picture,
          removePicture,
          copySettingsFrom: copy ? copy.value || null : null,
        }
        dialog.close()
      }
      dialog.onclose = () => {
        dialog.remove()
        resolve(result)
      }
      this.host.app().append(dialog)
      dialog.showModal()
      nameInput.focus()
    })
  }
}
