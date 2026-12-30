// Tools > VIbeStation: the player's own games for VIbeStation's emulators,
// each with a name, a description and a picture that the television shows.
// VIbeStation itself says which systems there are and what they open. No
// games and no places to get them are named here.
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { open } from '@tauri-apps/plugin-dialog'
import { icons } from './controls'
import { t } from './i18n'
import { esc } from './ui'
import type { Config } from './types'

export interface StationGame { key: string; file: string; title: string; description: string; picture: string | null }
export interface StationSystem {
  id: string
  plays: string
  emulator: string
  extensions: string[]
  corePresent: boolean
  missingBios: string[]
  gamesFolder: string
  games: StationGame[]
}
interface StationView { installed: boolean; outdated: boolean; systems: StationSystem[] }
interface Progress { name: string; bytes: number; total: number }
interface Edit { title: string; description: string; picture: number[] | null; removePicture: boolean }

export interface StationHost {
  config(): Config
  render(): void
  notice(text: unknown, error?: boolean): void
  busy(): boolean
  formatBytes(bytes: number): string
  app(): HTMLElement
  /** Installs a mod of VIbe's own from the store. */
  install(id: string): Promise<void>
  /** The store is installing something. */
  installing(): boolean
}

const TITLE_MAX = 120
const DESCRIPTION_MAX = 600
/** The longest side a picture is kept at. */
const PICTURE_SIDE = 640

function tx(source: string, ...args: (string | number)[]): string {
  return esc(t(source, ...args))
}

/** The end of a path, whichever slashes it has. */
const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path

export class Station {
  view: StationView | undefined
  system = ''
  link = ''
  private loading = false
  private adding: 'files' | 'link' | null = null
  private progress: Progress | undefined
  private pictures = new Map<string, string>()

  constructor(private host: StationHost) {
    void listen<Progress>('station-progress', event => {
      this.progress = event.payload
      const line = document.getElementById('station-progress')
      if (line) line.textContent = this.progressText()
    })
  }

  current(): StationSystem | undefined {
    const systems = this.view?.systems ?? []
    return systems.find(s => s.id === this.system) ?? systems.find(s => s.games.length) ?? systems[0]
  }

  async refresh(): Promise<void> {
    if (this.loading) return
    this.loading = true
    try {
      this.view = await invoke<StationView>('station_view', { config: this.host.config() })
      this.system = this.current()?.id ?? ''
    } catch (error) {
      this.host.notice(error, true)
    } finally {
      this.loading = false
      this.host.render()
    }
  }

  choose(id: string): void {
    this.system = id
    this.host.render()
  }

  async addFiles(): Promise<void> {
    const system = this.current()
    if (!system || this.adding) return
    const chosen = await open({
      title: t('Add games'),
      multiple: true,
      directory: false,
      filters: [{ name: system.plays, extensions: system.id === 'pc' ? system.extensions : [...system.extensions, 'bin', 'img', 'sub', 'ccd'] }],
    })
    const files = Array.isArray(chosen) ? chosen : chosen ? [chosen] : []
    if (files.length) await this.add('files', 'station_add_files', { files })
  }

  async addLink(): Promise<void> {
    const link = this.link.trim()
    if (!link || this.adding) return
    if (await this.add('link', 'station_add_link', { link })) {
      this.link = ''
      this.host.render()
    }
  }

  private async add(what: 'files' | 'link', command: string, args: Record<string, unknown>): Promise<boolean> {
    const system = this.current()
    if (!system) return false
    this.adding = what
    this.progress = undefined
    this.host.render()
    let fine = true
    try {
      await invoke(command, { config: this.host.config(), system: system.id, ...args })
      this.host.notice(t('Added to {0}.', system.plays))
    } catch (error) {
      fine = false
      this.host.notice(error, true)
    } finally {
      this.adding = null
      this.progress = undefined
      await this.refresh()
    }
    return fine
  }

  async cancel(): Promise<void> {
    await invoke('station_cancel')
  }

  async openFolder(): Promise<void> {
    const system = this.current()
    if (!system) return
    try {
      await invoke('station_open_folder', { config: this.host.config(), system: system.id })
    } catch (error) {
      this.host.notice(error, true)
    }
  }

  async edit(key: string): Promise<void> {
    const system = this.current()
    const game = system?.games.find(g => g.key === key)
    if (!system || !game) return
    const edit = await this.dialog(game)
    if (!edit) return
    try {
      await invoke('station_edit', { config: this.host.config(), system: system.id, edit: { key, ...edit } })
    } catch (error) {
      this.host.notice(error, true)
    }
    await this.refresh()
  }

  private async pictureOf(game: StationGame): Promise<string> {
    const name = game.picture ? fileName(game.picture) : ''
    if (!name) return ''
    let picture = this.pictures.get(name)
    if (!picture) {
      picture = await invoke<string>('station_picture', { config: this.host.config(), name })
      this.pictures.set(name, picture)
    }
    return picture
  }

  /** Puts the pictures into the list that was just drawn. */
  drawPictures(): void {
    for (const img of document.querySelectorAll<HTMLImageElement>('img[data-station-picture]')) {
      const game = this.current()?.games.find(g => g.key === img.dataset.stationPicture)
      if (game && !img.src) void this.pictureOf(game).then(src => { if (src) img.src = src }).catch(() => {})
    }
  }

  private progressText(): string {
    const p = this.progress
    if (!p) return this.adding === 'link' ? t('Reaching the link…') : t('Adding…')
    return p.total
      ? t('Adding {0} · {1}%', p.name, Math.floor((p.bytes / p.total) * 100))
      : t('Adding {0} · {1}', p.name, this.host.formatBytes(p.bytes))
  }

  private frame(body: string, actions = ''): string {
    return `
      <div class="runtimes-stack">
        <section class="runtimes-header-bar">
          <div class="runtimes-summary">
            <div class="runtimes-summary-top"><h2 class="card-title">VIbeStation</h2></div>
            ${body}
          </div>
          ${actions ? `<div class="runtimes-top-actions">${actions}</div>` : ''}
        </section>`
  }

  render(): string {
    const view = this.view
    if (!view) return this.frame(`<p class="runtime-detail">${tx('Loading your games…')}</p>`) + '</div>'
    if (!view.installed || view.outdated) {
      const busy = this.host.busy() || this.host.installing()
      return this.frame(
        `<p class="runtime-detail">${view.outdated
          ? tx('Update VIbeStation to manage its games here.')
          : tx('Emulators on the television in the living room, with your own games. It contains no games and no emulators.')}</p>`,
        `<button type="button" class="btn primary" data-action="station-install"${busy ? ' disabled' : ''}>${icons.download}<span>${view.outdated ? tx('Update VIbeStation') : tx('Install VIbeStation')}</span></button>`,
      ) + '</div>'
    }
    const system = this.current()
    if (!system) return this.frame('') + '</div>'
    const off = this.adding ? ' disabled' : ''
    const options = view.systems.map(s =>
      `<option value="${esc(s.id)}"${s.id === system.id ? ' selected' : ''}>${esc(s.plays)}${s.games.length ? ` (${s.games.length})` : ''}</option>`).join('')
    const missing = [
      system.corePresent ? '' : tx('{0} is not installed yet. Run get-cores.cmd in the VIbeStation5 folder.', system.emulator),
      system.missingBios.length ? tx('This system also needs: {0}', system.missingBios.join(', ')) : '',
    ].filter(Boolean).map(line => `<p class="runtime-detail setup-tag-warn">${line}</p>`).join('')
    const rows = system.games.map(game => `
        <article class="runtime-row station-game">
          <div class="profile-main">
            ${game.picture
              ? `<img class="station-art" data-station-picture="${esc(game.key)}" alt="">`
              : `<span class="station-art is-empty" aria-hidden="true">${esc([...game.title][0]?.toUpperCase() ?? '?')}</span>`}
            <div class="runtime-info">
              <h2 class="runtime-title"><bdi>${esc(game.title)}</bdi></h2>
              ${game.description ? `<p class="runtime-detail station-about"><bdi>${esc(game.description)}</bdi></p>` : ''}
              <p class="runtime-detail"><bdi dir="ltr" class="mod-path">${esc(game.file)}</bdi></p>
            </div>
          </div>
          <div class="runtime-actions">
            <button type="button" class="btn sm" data-action="station-edit" data-game="${esc(game.key)}" aria-label="${tx('Edit {0}', game.title)}"${off}>${tx('Edit')}</button>
          </div>
        </article>`).join('')
    return this.frame(
      `<p class="runtime-detail">${tx('Add games you own, or ones their makers give away. Their names, descriptions and pictures show on the television.')}</p>${missing}`,
      `<button type="button" class="btn sm" data-action="station-folder">${icons.folder}<span>${tx('Open folder')}</span></button>
       <button type="button" class="btn primary" data-action="station-add"${off}>${tx('Add games')}</button>`,
    ) + `
        <div class="station-bar">
          <div class="select-wrap">
            <select class="select-native" id="station-system" aria-label="${tx('System')}"${off}>${options}</select>
            <span class="select-chevron">${icons.chevron}</span>
          </div>
          ${system.id === 'pc' ? '' : `<input class="input" id="station-link" type="text" inputmode="url" spellcheck="false" autocomplete="off" placeholder="${tx('Link to a game file (https://…)')}" aria-label="${tx('Link to a game file (https://…)')}" value="${esc(this.link)}"${off}>
          <button type="button" class="btn" data-action="station-link"${off}>${icons.download}<span>${tx('Download')}</span></button>`}
        </div>
        ${this.adding ? `<div class="station-adding"><p class="runtime-detail" id="station-progress" role="status">${esc(this.progressText())}</p>
          <button type="button" class="btn sm" data-action="station-cancel">${tx('Stop')}</button></div>` : ''}
        <section class="card" aria-label="${esc(system.plays)}">${rows
          || `<div class="empty-state">${tx('No games for this system yet. It opens {0}.', system.extensions.map(e => '.' + e).join(', '))}</div>`}</section>
      </div>`
  }

  private dialog(game: StationGame): Promise<Edit | null> {
    return new Promise(resolve => {
      const dialog = document.createElement('dialog')
      dialog.className = 'version-picker profile-dialog'
      dialog.setAttribute('aria-labelledby', 'station-dialog-title')
      dialog.innerHTML = `
        <h2 id="station-dialog-title">${tx('Edit {0}', game.title)}</h2>
        <form method="dialog" class="profile-form">
          <div class="profile-picture-row">
            <img class="station-art lg" alt="">
            <div class="profile-picture-actions">
              <label class="btn sm">${tx('Choose picture')}<input type="file" accept="image/*" hidden></label>
              <button class="btn sm ghost" type="button" data-clear>${tx('Remove picture')}</button>
            </div>
          </div>
          <label class="profile-field">
            <span>${tx('Name')}</span>
            <input class="input" id="station-title" maxlength="${TITLE_MAX}" spellcheck="false" autocomplete="off" value="${esc(game.title)}">
            <small>${tx('Leave it empty to show the file\'s name.')}</small>
          </label>
          <label class="profile-field">
            <span>${tx('Description')}</span>
            <textarea class="input profile-textarea" id="station-description" maxlength="${DESCRIPTION_MAX}" rows="4">${esc(game.description)}</textarea>
          </label>
          <p class="profile-error" role="alert" hidden></p>
          <div class="version-actions">
            <button class="btn" type="button" data-cancel>${tx('Cancel')}</button>
            <button class="btn primary" type="submit">${tx('Save')}</button>
          </div>
        </form>`
      const preview = dialog.querySelector('img')!
      const clear = dialog.querySelector<HTMLButtonElement>('[data-clear]')!
      const error = dialog.querySelector<HTMLElement>('.profile-error')!
      let picture: number[] | null = null
      let removePicture = false
      const show = (src: string) => {
        if (src) preview.src = src
        else preview.removeAttribute('src')
        clear.hidden = !src
      }
      show('')
      if (game.picture) void this.pictureOf(game).then(src => { if (!picture && !removePicture) show(src) }).catch(() => {})
      dialog.querySelector<HTMLInputElement>('input[type=file]')!.onchange = async event => {
        const file = (event.target as HTMLInputElement).files?.[0]
        if (!file) return
        try {
          const made = await jpegOf(file)
          picture = made.bytes
          removePicture = false
          error.hidden = true
          show(made.url)
        } catch {
          error.textContent = t('That file is not a picture the launcher can show.')
          error.hidden = false
        }
      }
      clear.onclick = () => {
        picture = null
        removePicture = true
        show('')
      }
      let result: Edit | null = null
      dialog.querySelector<HTMLButtonElement>('[data-cancel]')!.onclick = () => dialog.close()
      dialog.querySelector('form')!.onsubmit = event => {
        event.preventDefault()
        const title = dialog.querySelector<HTMLInputElement>('#station-title')!.value.trim()
        // (Its file's name needs no name of its own.)
        const own = title === game.file.replace(/\.[^.]*$/, '') ? '' : title
        result = { title: own, description: dialog.querySelector<HTMLTextAreaElement>('#station-description')!.value.trim(), picture, removePicture }
        dialog.close()
      }
      dialog.onclose = () => {
        dialog.remove()
        resolve(result)
      }
      this.host.app().append(dialog)
      dialog.showModal()
      dialog.querySelector<HTMLInputElement>('#station-title')!.focus()
    })
  }
}

/** The player's picture as a JPEG that is no larger than it needs to be. */
async function jpegOf(file: File): Promise<{ bytes: number[]; url: string }> {
  const image = await createImageBitmap(file)
  const scale = Math.min(1, PICTURE_SIDE / Math.max(image.width, image.height))
  const canvas = document.createElement('canvas')
  canvas.width = Math.max(1, Math.round(image.width * scale))
  canvas.height = Math.max(1, Math.round(image.height * scale))
  const g = canvas.getContext('2d')!
  g.fillStyle = '#14101a'
  g.fillRect(0, 0, canvas.width, canvas.height)
  g.imageSmoothingQuality = 'high'
  g.drawImage(image, 0, 0, canvas.width, canvas.height)
  const blob = await new Promise<Blob | null>(done => canvas.toBlob(done, 'image/jpeg', 0.88))
  if (!blob) throw new Error('no picture')
  return { bytes: [...new Uint8Array(await blob.arrayBuffer())], url: canvas.toDataURL('image/jpeg', 0.88) }
}
