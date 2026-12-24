import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { Script } from 'node:vm'
import test from 'node:test'
import ts from 'typescript'

// The Builds tab's Check buttons must lead to a one-click update: checking
// VIbe's own row (or every row) asks VIbe's updater, and the row then offers
// Update & Restart. Run the real handlers and renderer with a stub backend.
const src = ts.createSourceFile('main.ts', readFileSync(new URL('../src/main.ts', import.meta.url), 'utf8'), ts.ScriptTarget.Latest)
const names = ['runBaseAction', 'checkForUpdates', 'renderTranslationBases']
const handlers = src.statements.filter(node => ts.isFunctionDeclaration(node) && names.includes(node.name?.text))
assert.equal(handlers.length, names.length)
const script = new Script(ts.transpileModule(handlers.map(node => node.getText(src)).join('\n'), {
  compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.None },
}).outputText, { filename: 'main.ts:builds' })

const base = (id, builtin, extra = {}) => ({
  id, name: id, author: '', repo: 'owner/' + id, badge: '', summary: '', builtin,
  installed: true, active: builtin, installedVersion: builtin ? 'v1.4.0' : 'v1.0.0',
  latestVersion: null, published: null, updateAvailable: false, folder: '', ...extra,
})

function fixture(latest) {
  const calls = []
  const state = {
    tab: 'Runtimes', baseCheckingId: null, baseBusyId: null, runtimeBusy: false, process: undefined,
    modsBusy: false, setupBusy: null, updateInfo: undefined, updateChecking: false, updateInstalling: false,
    updateDismissed: false, config: {}, notices: [],
    translationBases: [base('vibe', true), base('other', false)],
    t: (text, ...args) => args.reduce((s, a, i) => s.replace(`{${i}}`, a), text),
    tx: text => text, esc: String, icons: { download: '', refresh: '' },
    VIbeRootDir: () => 'F:\\fixture', renderBaseProgressSlot: () => '',
    renderPane() {}, drawUpdateUi() {}, setNotice: (text) => state.notices.push(String(text)),
    async invoke(command, args) {
      calls.push(command)
      if (command === 'check_update') {
        return { currentVersion: '1.4.0', latestVersion: latest, updateAvailable: latest !== '1.4.0' }
      }
      if (command === 'bases_check_update') {
        return [base('vibe', true, { latestVersion: 'v' + latest }), base('other', false, args.id ? {} : { latestVersion: 'v1.1.0', updateAvailable: true })]
      }
      throw new Error('unexpected ' + command)
    },
  }
  script.runInNewContext(state)
  return { state, calls }
}

const vibeRow = html => html.split('<article').find(row => row.includes('id="base-vibe"'))

test("checking VIbe's row asks its updater and offers Update & Restart", async () => {
  const { state, calls } = fixture('1.4.1')
  assert.ok(!vibeRow(state.renderTranslationBases()).includes('install-update'))
  await state.runBaseAction('check', 'vibe')
  assert.deepEqual(calls.sort(), ['bases_check_update', 'check_update'])
  const row = vibeRow(state.renderTranslationBases())
  assert.match(row, /data-action="install-update"/)
  assert.match(row, /v1\.4\.0 → v1\.4\.1/)
})

test('Check all updates also checks VIbe', async () => {
  const { state, calls } = fixture('1.4.1')
  await state.runBaseAction('check-all')
  assert.ok(calls.includes('check_update'))
  const html = state.renderTranslationBases()
  assert.match(vibeRow(html), /data-action="install-update"/)
  // The other base keeps its own Update button.
  assert.match(html, /data-base-action="install" data-base-id="other"/)
})

test('an up-to-date VIbe shows no update button', async () => {
  const { state } = fixture('1.4.0')
  await state.runBaseAction('check', 'vibe')
  assert.ok(!vibeRow(state.renderTranslationBases()).includes('install-update'))
})

test("checking another base leaves VIbe's updater alone", async () => {
  const { state, calls } = fixture('1.4.1')
  await state.runBaseAction('check', 'other')
  assert.deepEqual(calls, ['bases_check_update'])
})
