// What VIbe keeps on the disk, and its clean-up: the shader cache's size with
// its delete buttons (Download manager > VIbe Data), and the saves with their
// backups (Tools > Saves). The page's state lives here; main.ts renders it in
// its pane and passes it the clicks.
import { invoke } from '@tauri-apps/api/core'
import { icons } from './controls'
import { getLanguage, t } from './i18n'
import { esc } from './ui'

interface Amount { files: number; bytes: number }
interface Part { all: Amount; old: Amount }
export interface CacheUsage { shaders: Part; pipelines: Part }
interface Cleaned { deleted: Amount; kept: number }

interface Slot { name: string; title: string; path: string; saved: number }
interface Backup {
  id: string
  path: string
  made: number
  bytes: number
  slots: Slot[]
  saveGarage: boolean
  restorable: boolean
}
export interface SavesView { path: string; bytes: number; slots: Slot[]; backups: Backup[] }

/** What this needs from the rest of the page. */
export interface StorageHost {
  cacheDir(): string
  dataDir(): string
  render(): void
  notice(text: unknown, error?: boolean): void
  /** The title or another VIbe process runs, or an update is installed. */
  busy(): boolean
  /** Save Garage has the saves open. */
  editing(): boolean
  confirm(title: string, body: string, yes: string, danger?: boolean): Promise<boolean>
  formatBytes(bytes: number): string
}

function tx(source: string, ...args: (string | number)[]): string {
  return esc(t(source, ...args))
}

function when(seconds: number): string {
  return seconds ? new Date(seconds * 1000).toLocaleString(getLanguage()) : t('unknown date')
}

/** Something read from the backend for one folder. A folder changed
 * meanwhile makes the answer stale: it is dropped and asked for again. */
class Loaded<T> {
  value: T | null = null
  private folder: string | null = null
  private request = 0

  constructor(private command: string, private key: string, private host: StorageHost) {}

  /** The next render reads it again; the old value shows until then. */
  forget(): void {
    this.folder = null
    this.request++
  }

  /** Called while rendering: reads it when it was not read for `folder`. */
  want(folder: string): T | null {
    if (folder && this.folder !== folder) {
      if (this.shown !== folder) this.value = null
      this.folder = folder
      void this.load(folder)
    }
    return this.value
  }

  private shown: string | null = null

  private async load(folder: string): Promise<void> {
    const request = ++this.request
    try {
      const value = await invoke<T>(this.command, { [this.key]: folder })
      if (request !== this.request) return
      this.value = value
      this.shown = folder
    } catch (error) {
      if (request !== this.request) return
      this.host.notice(error, true)
    }
    this.host.render()
  }
}

export class Storage {
  private cache: Loaded<CacheUsage>
  private saves: Loaded<SavesView>
  private working: 'cache' | 'saves' | null = null

  constructor(private host: StorageHost) {
    this.cache = new Loaded('cache_usage', 'cacheDir', host)
    this.saves = new Loaded('saves_list', 'dataDir', host)
  }

  /** Both are read again when they are next on screen. */
  forget(): void {
    this.cache.forget()
    this.saves.forget()
  }

  renderCache(): string {
    const folder = this.host.cacheDir()
    if (!folder) return ''
    const usage = this.cache.want(folder)
    const locked = !!this.working || this.host.busy() || !usage
    const size = (n: number) => this.host.formatBytes(n)
    const all = usage ? usage.shaders.all.bytes + usage.pipelines.all.bytes : 0
    const old = usage ? usage.shaders.old.bytes + usage.pipelines.old.bytes : 0
    const detail = !usage
      ? `<p class="runtime-detail">${tx('Measuring the cache…')}</p>`
      : `<p class="runtime-detail">${tx('Translated shaders: {0}. Compiled pipelines: {1}.', size(usage.shaders.all.bytes), size(usage.pipelines.all.bytes))}</p>
            <p class="runtime-detail">${old ? tx('Left over from earlier builds and settings: {0}.', size(old)) : tx('Nothing left over to delete.')}</p>`
    return `
        <article class="runtime-row" id="cache-cleanup">
          <div class="runtime-info">
            <div class="runtime-title-line">
              <span class="dot ${old ? 'warn' : usage ? 'ok' : 'hollow'}"></span>
              <h2 class="runtime-title">${tx('Shader and pipeline clean-up')}</h2>
            </div>
            ${detail}
          </div>
          <div class="runtime-actions">
            <button type="button" class="btn sm" id="cache-clean-old" data-storage="cache-old"${locked || !old ? ' disabled' : ''}><span>${this.working === 'cache' ? tx('Deleting…') : tx('Delete leftovers')}</span></button>
            <button type="button" class="btn sm danger" id="cache-clean-all" data-storage="cache-everything"${locked || !all ? ' disabled' : ''}><span>${tx('Delete everything')}</span></button>
          </div>
        </article>`
  }

  renderSaves(): string {
    const folder = this.host.dataDir()
    if (!folder) return ''
    const saves = this.saves.want(folder)
    const locked = !!this.working || this.host.busy() || this.host.editing()
    const off = locked ? ' disabled' : ''
    const slots = saves?.slots ?? []
    const backups = saves?.backups ?? []
    const loading = `<div class="empty-state">${tx('Reading your saves…')}</div>`
    const slotRows = slots.map(slot => `
          <article class="runtime-row">
            <div class="runtime-info">
              <div class="runtime-title-line">
                <h3 class="runtime-title">${esc(slot.title || slot.name)}</h3>
                <span class="runtime-tag">${esc(slot.name)}</span>
              </div>
              <p class="runtime-detail">${esc(when(slot.saved))}</p>
            </div>
            <div class="runtime-actions">
              <button type="button" class="btn sm danger" data-storage="save-delete" data-path="${esc(slot.path)}"${off}><span>${tx('Delete')}</span></button>
            </div>
          </article>`).join('')
    const backupRows = backups.map(backup => {
      const which = `data-id="${esc(backup.id)}" data-garage="${backup.saveGarage ? '1' : ''}"`
      const tag = backup.saveGarage ? (backup.slots[0]?.name ?? '') : t('Saves: {0}', backup.slots.length)
      return `
          <article class="runtime-row">
            <div class="runtime-info">
              <div class="runtime-title-line">
                <h3 class="runtime-title">${esc(when(backup.made))}</h3>
                <span class="runtime-tag">${backup.saveGarage ? tx('Save Garage backup') : tx('VIbe backup')}</span>
                ${tag ? `<span class="runtime-tag">${esc(tag)}</span>` : ''}
                ${backup.saveGarage && !backup.restorable ? `<span class="runtime-tag">${tx('From another profile')}</span>` : ''}
              </div>
              <p class="runtime-detail">${esc(this.host.formatBytes(backup.bytes))} · <bdi dir="ltr">${esc(backup.id)}</bdi></p>
            </div>
            <div class="runtime-actions">
              <button type="button" class="btn sm" data-storage="backup-restore" ${which}${locked || !backup.restorable ? ' disabled' : ''}><span>${tx('Restore')}</span></button>
              <button type="button" class="btn sm icon-only ghost" data-storage="folder" ${which} title="${tx('Open folder')}" aria-label="${tx('Open folder')}">${icons.folder}</button>
              <button type="button" class="btn sm danger" data-storage="backup-delete" ${which}${off}><span>${tx('Delete')}</span></button>
            </div>
          </article>`
    }).join('')
    return `
      <section class="runtimes-header-bar">
        <div class="runtimes-summary">
          <div class="runtimes-summary-top">
            <h2 class="card-title">${tx('Your saves')}</h2>
            ${saves ? `<span class="readiness-pill"><span class="dot ${slots.length ? 'ok' : 'hollow'}"></span><span>${tx('Saves: {0}', slots.length)}</span></span>` : ''}
          </div>
          <p class="runtime-detail"><bdi dir="ltr" class="mod-path">${esc(saves?.path ?? folder)}</bdi></p>
          ${locked && !this.working ? `<p class="runtime-detail setup-tag-warn">${tx('Close the game and Save Garage to change your saves.')}</p>` : ''}
        </div>
        <div class="runtimes-top-actions">
          <button type="button" class="btn sm" data-storage="refresh">${icons.refresh}<span>${tx('Recheck')}</span></button>
          <button type="button" class="btn sm" data-storage="folder"${slots.length ? '' : ' disabled'}>${icons.folder}<span>${tx('Open folder')}</span></button>
          <button type="button" class="btn primary" data-storage="back-up"${locked || !slots.length ? ' disabled' : ''}><span>${tx('Back up now')}</span></button>
        </div>
      </section>
      <section class="card" aria-label="${tx('Your saves')}">${saves ? slotRows || `<div class="empty-state">${tx('No story saves yet.')}</div>` : loading}</section>
      <section class="card" aria-label="${tx('Backups')}">
        <h3 class="adv-section-title">${tx('Backups')}</h3>
        ${saves ? backupRows || `<div class="empty-state">${tx('No backups yet.')}</div>` : loading}
      </section>`
  }

  async act(button: HTMLElement): Promise<void> {
    const { storage: action, id = '', garage, path = '' } = button.dataset
    const saveGarage = !!garage
    const dataDir = this.host.dataDir()
    const yes = (title: string, body: string, ok: string, danger = true) => this.host.confirm(title, body, ok, danger)
    switch (action) {
      case 'refresh':
        this.forget()
        this.host.render()
        break
      case 'folder':
        try {
          await invoke('saves_open_folder', { dataDir, id: id || null, saveGarage })
        } catch (error) {
          this.host.notice(error, true)
        }
        break
      case 'cache-old':
      case 'cache-everything':
        await this.clean(action === 'cache-old')
        break
      case 'back-up':
        await this.change('saves_back_up', { dataDir }, t('Backup made.'))
        break
      case 'backup-restore':
        if (await yes(t('Restore this backup?'), t('Your current saves are backed up first.'), t('Restore'), false)) {
          await this.change('saves_restore', { dataDir, id, saveGarage }, t('Backup restored.'))
        }
        break
      case 'backup-delete':
        if (await yes(t('Delete this backup?'), t('This cannot be undone.'), t('Delete'))) {
          await this.change('saves_delete_backup', { dataDir, id, saveGarage }, t('Backup deleted.'))
        }
        break
      case 'save-delete': {
        const slot = this.saves.value?.slots.find(s => s.path === path)
        if (slot && await yes(t('Delete {0}?', slot.title || slot.name), t('All your saves are backed up first, so you can bring it back.'), t('Delete'))) {
          await this.change('saves_delete', { dataDir, path }, t('Save deleted. A backup was kept.'))
        }
        break
      }
    }
  }

  private async clean(old: boolean): Promise<void> {
    const usage = this.cache.value
    const cacheDir = this.host.cacheDir()
    if (!usage || !cacheDir) return
    const bytes = old ? usage.shaders.old.bytes + usage.pipelines.old.bytes : usage.shaders.all.bytes + usage.pipelines.all.bytes
    const size = this.host.formatBytes(bytes)
    const ok = old
      ? await this.host.confirm(t('Delete the leftovers?'), t('This deletes {0} of shaders and pipelines that were not used lately or belong to an earlier build. Any that are needed again are made again.', size), t('Delete leftovers'))
      : await this.host.confirm(t('Delete all shaders and pipelines?'), t('This deletes {0}. The next start has to make every shader and pipeline again, which can take a long time. Your saves and settings are not touched.', size), t('Delete everything'))
    // The folder may have been changed, or the title started, meanwhile.
    if (!ok || this.host.cacheDir() !== cacheDir) return
    await this.work('cache', async () => {
      const done = await invoke<Cleaned>('cache_clean', { cacheDir, scope: old ? 'old' : 'everything' })
      const kept = done.kept ? ' ' + t('{0} files were in use and kept.', done.kept) : ''
      return t('Deleted {0} ({1} files).', this.host.formatBytes(done.deleted.bytes), done.deleted.files) + kept
    })
  }

  private async change(command: string, args: Record<string, unknown>, done: string): Promise<void> {
    if (args.dataDir !== this.host.dataDir()) return
    await this.work('saves', async () => {
      await invoke(command, args)
      return done
    })
  }

  private async work(what: 'cache' | 'saves', run: () => Promise<string>): Promise<void> {
    if (this.working) return
    this.working = what
    this.host.render()
    try {
      this.host.notice(await run())
    } catch (error) {
      this.host.notice(error, true)
    } finally {
      this.working = null
      this.forget()
      this.host.render()
    }
  }
}
