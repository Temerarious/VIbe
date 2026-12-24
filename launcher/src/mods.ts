import { icons } from './controls'
import { t } from './i18n'
import { esc, renderSwitch } from './ui'

type ModFile = { name: string; enabled: boolean; conflict: boolean }
type NativeMod = ModFile & { path: string; folder: string; shadowed: boolean; viaAsiHost: boolean }
type Vise = {
  enabled: boolean; canToggle: boolean; pluginsDir: string; scriptsDir: string
  watch: boolean; plugins: ModFile[]; scripts: ModFile[]
}
export interface ModList {
  folders: { path: string; exists: boolean; default: boolean; fromEnv: boolean }[]
  mods: NativeMod[]
  noMods: boolean
  warnings: string[]
  vise: Vise | null
}

// Each row is bound to the exact file shown. A rescan or reordering never
// retargets a click to another file at the same position.
export type ModChange =
  | { kind: 'native' | 'vise' }
  | { kind: 'file'; path: string }
  | { kind: 'plugin' | 'script'; name: string }

export function renderMods(list: ModList | undefined, extra: string, nativeOff: boolean, busy: boolean) {
  const refresh = `<button class="btn sm" id="mods-refresh" data-action="mods-refresh">${icons.refresh}${esc(t('Refresh'))}</button>`
  if (!list) return `<div class="mod-head">${refresh}</div>`
  function folder(kind: string, path: string, title: string) {
    return `<div class="mod-folder">
      <div><strong>${esc(title)}</strong><bdi class="mod-path" dir="ltr">${esc(path)}</bdi></div>
      <button class="btn sm" data-action="mods-open" data-folder="${kind}" id="mods-open-${kind}">${icons.folder}${esc(t('Open folder'))}</button>
    </div>`
  }
  function row(label: string, change: ModChange, checked: boolean, note = '', locked = false) {
    const key = encodeURIComponent(JSON.stringify(change))
    return `<label class="mod-row"><span><bdi>${esc(label)}</bdi>${note ? `<small>${esc(note)}</small>` : ''}</span>
      ${renderSwitch('mod', key, label, checked, busy || locked)}</label>`
  }
  const disabled = nativeOff || list.noMods
  const paused = t('Inactive')
  const conflict = t('File conflict')
  const native = list.folders.map(dir => {
    const kind = dir.default ? 'default' : 'extra'
    const title = dir.fromEnv ? 'VIbe_MODS_DIR' : dir.default ? t('Mods folder') : t('Extra mods folder')
    const files = list.mods.filter(file => file.folder === dir.path)
    return folder(kind, dir.path, title) + files.map(file => {
      const note = file.conflict ? conflict : file.shadowed ? t('Duplicate name') : disabled ? paused : file.viaAsiHost ? 'ASI host' : ''
      return row(file.name, { kind: 'file', path: file.path }, file.enabled, note, file.conflict)
    }).join('')
  }).join('')
  const vise = list.vise
  function group(kind: 'plugin' | 'script', path: string, files: ModFile[]) {
    const title = kind === 'plugin' ? t('Plugins') : t('Scripts')
    const inactive = !vise?.enabled || (kind === 'script' &&
      !vise.plugins.some(file => file.enabled && file.name.toLowerCase() === 'vise-luau.asi'))
    return folder(kind + 's', path, title) + files.map(file =>
      row(file.name, { kind, name: file.name }, file.enabled, file.conflict ? conflict : inactive ? paused : '', file.conflict),
    ).join('')
  }
  const visePanel = vise ? `
    <section class="card">
      ${row('VISE', { kind: 'vise' }, vise.enabled, vise.canToggle ? '' : t('Check the VISE installation.'), !vise.canToggle)}
      ${group('plugin', vise.pluginsDir, vise.plugins)}
      ${group('script', vise.scriptsDir, vise.scripts)}
      ${vise.scripts.length ? `<p class="setting-desc">${esc(t('Scripts require vise-luau.asi.'))} ${vise.watch ? '' : esc(t('Live reload is off.'))}</p>` : ''}
    </section>` : ''
  return `<div class="mods-installed">
    <div class="mod-head"><p class="setting-desc">${esc(t('Only add mods you trust. Copy .dll or .asi files directly into the mods folder.'))}</p>${refresh}</div>
    ${busy ? `<p class="callout" role="status">${esc(t('Stop the current operation before changing mods.'))}</p>` : ''}
    ${list.warnings.length ? `<details class="mod-warning"><summary>${esc(t('Check your mod folders.'))}</summary>
      ${list.warnings.map(warning => `<bdi class="mod-path">${esc(warning)}</bdi>`).join('')}</details>` : ''}
    <section class="card">
      ${row(t('Native mods'), { kind: 'native' }, !disabled, list.noMods ? 'VIbe_NO_MODS=1' : '', list.noMods)}
      ${native || `<p class="setting-desc">${esc(t('Select the game folder and VIbe.exe.'))}</p>`}
      ${list.mods.length === 0 ? `<p class="setting-desc">${esc(t('No native mods found.'))}</p>` : ''}
      <div class="mod-head">
        <div><strong>${esc(t('Extra mods folder'))}</strong>
          <p class="setting-desc">${esc(t('Optional. Mods here load first.'))}</p>
          ${extra && !list.folders.some(f => f.path === extra) ? `<bdi class="mod-path" dir="ltr">${esc(extra)}</bdi>` : ''}
        </div>
        <div class="mod-buttons">
          ${extra ? `<button id="mods-clear" class="btn sm" data-action="mods-clear" ${busy ? 'disabled' : ''}>${esc(t('Clear'))}</button>` : ''}
          <button id="mods-browse" class="btn sm" data-action="mods-browse" ${busy ? 'disabled' : ''}>${esc(t('Browse'))}</button>
        </div>
      </div>
    </section>
    ${visePanel}
    <div class="mod-head"><p class="setting-desc">${esc(t('Check the console for mods that failed to load.'))}</p>
      <button class="btn sm" data-tab="Console">${esc(t('Console'))}</button></div>
  </div>`
}

// ---------------------------------------------------------------------------
// The Mod Store
// ---------------------------------------------------------------------------

export interface StoreItem {
  id: string; name: string; author: string; summary: string; repo: string
  needs: string[]; provides: string | null
  installed: string | null; latest: string | null; published: string | null; notes: string | null
  update: boolean; present: boolean; missing: string[]; conflicts: string[]
  category: string; manual: boolean
}
export interface StoreView {
  catalog: string; found: boolean; ready: boolean
  components: StoreItem[]; mods: StoreItem[]
  categories: string[]; category: string | null; signedIn: string | null
  warnings: string[]
}

/** The store's categories, by the backend's ids (store.rs CATEGORIES). */
export function categoryLabel(id: string): string {
  switch (id) {
    case 'mod-menus': return t('Mod Menus')
    case 'multiplayer': return t('Multiplayer')
    case 'graphics': return t('Graphics')
    case 'script-hooks': return t('Script Hooks')
    case 'character': return t('Character')
    case 'vehicles': return t('Vehicles')
    case 'missions': return t('Missions')
    case 'entertainment': return t('Entertainment')
    case 'maps': return t('Maps')
    default: return id
  }
}
export interface StoreProgress { id: string; stage: string; bytes: number; total: number }
export type ModsView = 'installed' | 'store'

/** The two large tabs at the top of the Mod Manager. */
export function renderModsTabs(view: ModsView, store: StoreView | undefined): string {
  const updates = store ? [...store.components, ...store.mods].filter(item => item.update).length : 0
  const tab = (id: ModsView, label: string, extra = '') =>
    `<button type="button" class="mm-tab" role="tab" id="mods-view-${id}" data-mods-view="${id}" aria-selected="${view === id}">${esc(t(label))}${extra}</button>`
  return `<div class="mm-tabs" role="tablist" aria-label="${esc(t('Mod Manager'))}">
    ${tab('installed', 'Installed')}
    ${tab('store', 'Mod Store', updates ? `<span class="mm-badge" title="${esc(t('Updates available'))}">${updates}</span>` : '')}
  </div>`
}

function when(iso: string | null): string {
  if (!iso) return ''
  const date = new Date(iso)
  return Number.isNaN(date.getTime()) ? '' : date.toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: 'numeric' })
}

function loaderName(store: StoreView, need: string): string {
  return store.components.find(item => item.provides === need)?.name ?? need
}

function progressText(progress: StoreProgress | undefined): string {
  if (!progress) return t('Working…')
  if (progress.stage === 'download') {
    const mb = (n: number) => (n / 1048576).toFixed(1)
    return progress.total > 0
      ? t('Downloading {0} / {1} MB', mb(progress.bytes), mb(progress.total))
      : t('Downloading {0} MB', mb(progress.bytes))
  }
  if (progress.stage === 'install') return t('Placing files {0} / {1}', progress.bytes, progress.total)
  return t('Checking GitHub…')
}

function storeButtons(item: StoreItem, store: StoreView, busyId: string | null, locked: boolean): string {
  const off = locked || busyId !== null || !store.ready
  const blocked = item.missing.length > 0 || item.conflicts.length > 0
  const needs = item.missing.map(need => loaderName(store, need)).join(', ')
  const why = item.conflicts.length ? t('Cannot run beside {0}', item.conflicts.join(', ')) : t('Needs {0} first', needs)
  const disabled = (reason: boolean) => (off || reason ? ' disabled' : '')
  const buttons: string[] = []
  if (item.manual && !item.installed) {
    // Installed by its own setup or by hand: its page says how.
    buttons.push(`<button type="button" class="btn sm primary" id="store-page-${esc(item.id)}" data-action="store-page" data-store-id="${esc(item.id)}" title="${esc(item.repo)}">${esc(t('Install from its page'))}</button>`)
    return buttons.join('')
  }
  if (!item.installed) {
    buttons.push(`<button type="button" class="btn sm primary" id="store-install-${esc(item.id)}" data-action="store-install" data-store-id="${esc(item.id)}"${disabled(blocked)}${blocked ? ` title="${esc(why)}"` : ''}>${icons.download}${esc(t('Install'))}</button>`)
  } else {
    // The install button stays in its place: locked and reading Installed
    // while the version is current, unlocked as Update when a newer release
    // is found (the update replaces the mod's files).
    if (item.update) {
      buttons.push(`<button type="button" class="btn sm primary" id="store-install-${esc(item.id)}" data-action="store-install" data-store-id="${esc(item.id)}"${disabled(blocked)}>${icons.refresh}${esc(t('Update'))}</button>`)
    } else {
      buttons.push(`<button type="button" class="btn sm store-installed" id="store-install-${esc(item.id)}" disabled aria-disabled="true" title="${esc(t('Installed {0}', item.installed))}">${icons.check}${esc(t('Installed'))}</button>`)
    }
    buttons.push(`<button type="button" class="btn sm" id="store-remove-${esc(item.id)}" data-action="store-remove" data-store-id="${esc(item.id)}"${disabled(false)}>${esc(t('Remove'))}</button>`)
  }
  buttons.push(`<button type="button" class="btn sm ghost" id="store-page-${esc(item.id)}" data-action="store-page" data-store-id="${esc(item.id)}" title="${esc(item.repo)}">${esc(t('Page'))}</button>`)
  return buttons.join('')
}

function versionLine(item: StoreItem): string {
  const parts: string[] = []
  if (item.installed) parts.push(t('Installed {0}', item.installed))
  if (item.latest && item.latest !== item.installed) parts.push(t('Latest {0}', item.latest))
  else if (!item.installed && item.latest) parts.push(item.latest)
  const date = when(item.published)
  if (date) parts.push(date)
  return parts.map(esc).join(' · ')
}

function storeCard(item: StoreItem, store: StoreView, logo: string, busyId: string | null, progress: StoreProgress | undefined, locked: boolean): string {
  const badges = item.needs.map(need => {
    const missing = item.missing.includes(need)
    return `<span class="store-badge${missing ? ' missing' : ''}" title="${esc(missing ? t('Not installed yet') : t('Installed'))}">${esc(t('Needs {0}', loaderName(store, need)))}</span>`
  }).join('') + item.conflicts.map(name =>
    `<span class="store-badge missing">${esc(t('Cannot run beside {0}', name))}</span>`).join('')
  const state = item.update
    ? `<span class="store-state update">${esc(t('Update available'))}</span>`
    : item.installed ? `<span class="store-state ok">${icons.check}${esc(t('Installed'))}</span>` : ''
  const busy = busyId === item.id
  return `<article class="store-card${item.installed ? ' is-installed' : ''}" id="store-card-${esc(item.id)}">
    <div class="store-art" aria-hidden="true">${logo ? `<img src="${esc(logo)}" alt="">` : '<span>V</span>'}</div>
    <div class="store-body">
      <header><h3><bdi>${esc(item.name)}</bdi></h3>${state}</header>
      ${item.author ? `<p class="store-author">${esc(t('by {0}', item.author))}</p>` : ''}
      <p class="store-summary">${esc(item.summary)}</p>
      <div class="store-badges">${badges}</div>
      <p class="store-version">${versionLine(item) || esc(t('Version unknown until GitHub answers'))}</p>
      ${busy ? `<p class="store-progress" id="store-progress" role="status">${esc(progressText(progress))}</p>` : ''}
      <div class="store-actions">${storeButtons(item, store, busyId, locked)}</div>
    </div>
  </article>`
}

function loaderRow(item: StoreItem, store: StoreView, busyId: string | null, progress: StoreProgress | undefined, locked: boolean): string {
  const status = item.installed
    ? t('Installed {0}', item.installed)
    : item.present ? t('Found beside VIbe.exe') : t('Not installed')
  const users = store.mods.filter(mod => mod.needs.includes(item.provides ?? '')).length
  // A loader someone installed by hand is left to them.
  const actions = item.present && !item.installed
    ? `<button type="button" class="btn sm ghost" data-action="store-page" data-store-id="${esc(item.id)}">${esc(t('Page'))}</button>`
    : storeButtons(item, store, busyId, locked)
  return `<div class="store-loader" id="store-card-${esc(item.id)}">
    <div><strong><bdi>${esc(item.name)}</bdi></strong>
      <span class="store-state${item.present || item.installed ? ' ok' : ''}">${esc(status)}</span>
      ${item.update ? `<span class="store-state update">${esc(t('Update available'))}</span>` : ''}
      <p class="setting-desc">${esc(item.summary)} ${users ? esc(t('{0} store mods use it.', users)) : ''}</p>
      ${busyId === item.id ? `<p class="store-progress" id="store-progress" role="status">${esc(progressText(progress))}</p>` : ''}
    </div>
    <div class="store-actions">${actions}</div>
  </div>`
}

/** Signing in to GitHub, at the top of the store. */
function githubBar(store: StoreView | undefined, signing: boolean): string {
  if (store?.signedIn) {
    return `<section class="card store-github" id="store-github">
      <p class="setting-desc">${esc(t('Signed in to GitHub as {0}', store.signedIn))}</p>
      <div class="mod-buttons"><button type="button" class="btn sm" id="store-sign-out" data-action="store-sign-out"${signing ? ' disabled' : ''}>${esc(t('Sign out'))}</button></div>
    </section>`
  }
  return `<section class="card store-github" id="store-github">
    <p class="setting-desc">${esc(t('Sign in to GitHub with a token so the store can check more mods each hour. It is kept on this PC only.'))}</p>
    <div class="mod-buttons">
      <input type="password" class="input store-token" id="store-token" autocomplete="off" spellcheck="false" aria-label="${esc(t('GitHub token'))}" placeholder="${esc(t('GitHub token'))}"${signing ? ' disabled' : ''}>
      <button type="button" class="btn sm primary" id="store-sign-in" data-action="store-sign-in"${signing ? ' disabled' : ''}>${esc(t('Sign in'))}</button>
      <button type="button" class="btn sm ghost" id="store-token-page" data-action="store-token-page">${esc(t('Create a token'))}</button>
    </div>
  </section>`
}

/** The category tabs; the selected one's mods are checked with GitHub. */
function categoryTabs(store: StoreView, selected: string | null): string {
  return `<div class="underline-tabs store-categories" role="tablist" aria-label="${esc(t('Mods'))}">
    ${store.categories.map(id => {
      const count = store.mods.filter(item => item.category === id).length
      const updates = store.mods.filter(item => item.category === id && item.update).length
      return `<button type="button" class="underline-tab" role="tab" id="store-category-${esc(id)}" data-store-category="${esc(id)}" aria-selected="${selected === id}">${esc(categoryLabel(id))} <span class="store-count">${count}</span>${updates ? `<span class="mm-badge">${updates}</span>` : ''}</button>`
    }).join('')}
  </div>`
}

export function renderStore(store: StoreView | undefined, logo: string, busyId: string | null, progress: StoreProgress | undefined, locked: boolean, loading: boolean, category: string | null = null, signing = false): string {
  const head = `<div class="mod-head">
    <p class="setting-desc">${esc(t('Mods published on GitHub. Each one is placed in the folder its loader reads, and an update replaces only its own files.'))}</p>
    <div class="mod-buttons">
      <button type="button" class="btn sm" id="store-refresh" data-action="store-refresh"${loading || busyId ? ' disabled' : ''}>${icons.refresh}${esc(t('Check for updates'))}</button>
      <button type="button" class="btn sm ghost" id="store-catalog" data-action="store-catalog">${icons.folder}${esc(t('Catalog folder'))}</button>
    </div>
  </div>`
  const github = githubBar(store, signing)
  if (!store) return `${github}${head}<p class="setting-desc" role="status">${esc(t(loading ? 'Loading the store…' : 'The store did not load.'))}</p>`
  const warnings = store.warnings.length
    ? `<details class="mod-warning"><summary>${esc(t('Some store items could not be checked.'))}</summary>
        ${store.warnings.map(warning => `<bdi class="mod-path">${esc(warning)}</bdi>`).join('')}</details>`
    : ''
  const ready = store.ready ? '' : `<p class="callout">${esc(t('Select the game folder and VIbe.exe.'))}</p>`
  let list: string
  if (!category) {
    list = `<p class="setting-desc">${esc(t('Choose a category to see its mods.'))}</p>`
  } else if (store.category !== category && loading) {
    list = `<p class="setting-desc" role="status">${esc(t('Loading the store…'))}</p>`
  } else {
    const items = store.mods.filter(item => item.category === category)
    list = items.length
      ? `<div class="store-grid">${items.map(item => storeCard(item, store, logo, busyId, progress, locked)).join('')}</div>`
      : `<p class="setting-desc">${esc(t('No mods in this category yet.'))}</p>`
  }
  return `${github}${head}${ready}${warnings}
    <h3 class="store-heading">${esc(t('Mods'))} <span class="store-count">${store.mods.length}</span></h3>
    ${categoryTabs(store, category)}
    <div class="store-category" role="tabpanel">${list}</div>`
}

/** Download Manager -> Mods: VISE & ViceHook loaders plus installed store mods (update/delete). */
export function renderDownloadsMods(store: StoreView | undefined, busyId: string | null, progress: StoreProgress | undefined, locked: boolean, loading: boolean): string {
  const head = `<div class="mod-head">
    <p class="setting-desc">${esc(t('Install or update mod loaders (VISE, ViceHook) and manage updates or removal of downloaded mods.'))}</p>
    <div class="mod-buttons">
      <button type="button" class="btn sm" id="store-refresh" data-action="store-refresh"${loading || busyId ? ' disabled' : ''}>${icons.refresh}${esc(t('Check for updates'))}</button>
    </div>
  </div>`
  if (!store) {
    return `<div class="runtimes-stack">${head}<p class="setting-desc" role="status">${esc(t(loading ? 'Loading mods…' : 'Select VIbe.exe first to manage mods.'))}</p></div>`
  }
  const loaders = store.components.length
    ? `<section class="card store-loaders"><h3 class="store-heading">${esc(t('Mod loaders'))}</h3>
        ${store.components.map(item => loaderRow(item, store, busyId, progress, locked)).join('')}</section>`
    : ''
  const installedMods = store.mods.filter(item => item.installed)
  const modsCard = `<section class="card">
    <h3 class="store-heading">${esc(t('Downloaded mods'))} <span class="store-count">${installedMods.length}</span></h3>
    ${
      installedMods.length
        ? installedMods.map(item => `<div class="store-loader" id="store-card-${esc(item.id)}">
            <div>
              <strong><bdi>${esc(item.name)}</bdi></strong>
              <span class="store-state ok">${esc(item.installed ?? '')}</span>
              ${item.update ? `<span class="store-state update">${esc(t('Update available'))}${item.latest ? ` (${esc(item.latest)})` : ''}</span>` : ''}
              <p class="setting-desc">${esc(item.summary)}</p>
              ${busyId === item.id ? `<p class="store-progress" id="store-progress" role="status">${esc(progressText(progress))}</p>` : ''}
            </div>
            <div class="store-actions">${storeButtons(item, store, busyId, locked)}</div>
          </div>`).join('')
        : `<p class="setting-desc">${esc(t('No mods downloaded from the Mod Store yet.'))}</p>`
    }
  </section>`
  return `<div class="runtimes-stack">${head}${loaders}${modsCard}</div>`
}

/** The Installed tab's list of what the store put in. */
export function renderStoreInstalled(store: StoreView | undefined, busyId: string | null, progress: StoreProgress | undefined, locked: boolean): string {
  if (!store?.found) return ''
  const items = [...store.components, ...store.mods].filter(item => item.installed)
  if (!items.length) return ''
  return `<section class="card">
    <h3 class="store-heading">${esc(t('From the Mod Store'))}</h3>
    ${items.map(item => `<div class="store-loader">
      <div><strong><bdi>${esc(item.name)}</bdi></strong> <span class="store-state ok">${esc(item.installed ?? '')}</span>
        ${item.update ? `<span class="store-state update">${esc(t('Update available'))}</span>` : ''}
        ${busyId === item.id ? `<p class="store-progress" id="store-progress" role="status">${esc(progressText(progress))}</p>` : ''}</div>
      <div class="store-actions">${storeButtons(item, store, busyId, locked)}</div>
    </div>`).join('')}
  </section>`
}

export function storeProgressText(progress: StoreProgress | undefined): string {
  return progressText(progress)
}
