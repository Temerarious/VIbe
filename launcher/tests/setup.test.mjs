import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { registerHooks } from 'node:module'
import { Script } from 'node:vm'
import test from 'node:test'
import ts from 'typescript'
import { icons, pathsReady } from '../src/controls.ts'

// Resolve the extensionless imports that Vite normally handles.
registerHooks({
  resolve(specifier, context, next) {
    return next(specifier.startsWith('./locales/') || specifier === './i18n' ? specifier + '.ts' : specifier, context)
  },
})
const { esc } = await import('../src/ui.ts')

// The first run and the page of what is made on this PC, with a stub backend.
const src = ts.createSourceFile('main.ts', readFileSync(new URL('../src/main.ts', import.meta.url), 'utf8'), ts.ScriptTarget.Latest)
const names = ['refreshProgram', 'setUp', 'removeProgram', 'canSetUp', 'needsSetup', 'renderFirstRunSetup', 'renderProgram', 'renderCopyNotice', 'isBusyProcess', 'renderMethodRow', 'switchMethod', 'launchOwner']
const handlers = src.statements.filter(node => ts.isFunctionDeclaration(node) && names.includes(node.name?.text))
assert.equal(handlers.length, names.length)
const script = new Script(ts.transpileModule(handlers.map(node => node.getText(src)).join('\n'), {
  compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.None },
}).outputText, { filename: 'main.ts:setup' })

const ok = { state: 'ok', detail: 'Ready' }
function fixture({ gameDir = ok, program = { available: true, ready: false, folder: 'F:\\VIbe\\bases\\vibe-2.0' }, failures = [], rtx = true } = {}) {
  const calls = [], notices = []
  const state = {
    calls, notices, icons, esc, pathsReady, failures, program, answer: true, upscaler: 'default',
    t: (text, ...args) => args.reduce((s, a, i) => s.replace(`{${i}}`, a), text), backendText: String,
    tab: 'Play', downloadsView: 'builds', config: { paths: { gameDir: 'F:\\title' }, launch: { translationBase: 'vibe-2.0', resolution: '1664x936' } },
    METHODS: [{ value: 'translation', label: 'Translation' }, { value: 'vibe-2.0', label: 'Native' }], switching: false,
    boot: {}, definitions: new Map(), values: { upscaler: 'dlss' }, flushSettingWrites: async () => { calls.push(['flush', state.config.launch.translationBase]) },
    saveConfig: async () => { calls.push(['save', state.config.launch.translationBase]); if (state.saveFails) throw new Error('no room') },
    refreshSettings: async () => { calls.push('settings') },
    renderSegmentedHtml: (kind, key, current, options, disabled) => `<method ${current}${disabled ? ' disabled' : ''}>`,
    pathStates: { gameDir, dataDir: ok, cacheDir: ok }, hardware: {}, packages: [{ id: 'agility' }],
    runtimesChecked: true, pending: [], settingUp: false, starting: false, process: undefined,
    runtimeBusy: false, modsBusy: false, updateInstalling: false,
    selectedRuntimes: () => ({ pending: state.pending }), isRtxGpu: () => rtx,
    settingValue: () => state.upscaler, saveTitleSetting: (key, value) => calls.push([key, value]),
    selectTab: tab => { state.tab = tab }, updateChrome() {}, renderPane() {},
    setNotice: text => notices.push(String(text)), showRuntimeFailures: list => notices.push(list.map(f => f.id).join()),
    installRecommendedRuntimes: async () => { calls.push('runtimes'); return state.failures },
    launchProcess: async kind => { calls.push(kind) },
    tools: { confirm: async () => state.answer },
    invoke: async command => {
      calls.push(command)
      if (command === 'base_settings') return { definitions: [{ key: 'resolution', choices: ['1920x1080'] }] }
      if (command === 'program_view') return program
      if (command === 'program_remove') return { ...program, ready: false }
      throw new Error('unexpected ' + command)
    },
  }
  state.tx = (...args) => esc(state.t(...args))
  script.runInNewContext(state)
  return state
}
const setUpButton = html => html.match(/<button[^>]*data-action="setup"[^>]*>/)[0]

test('the first run goes from the title folder to the runtimes to the program', async () => {
  const s = fixture({ gameDir: { state: 'missing', detail: 'Not set' } })
  assert.match(setUpButton(s.renderFirstRunSetup()), / disabled/)
  await s.setUp()
  assert.deepEqual(s.calls, [], 'nothing starts without a title folder')
  s.pathStates.gameDir = ok
  s.pending = [{ id: 'dlss', title: 'NVIDIA DLSS' }]
  const html = s.renderFirstRunSetup()
  assert.equal(html.match(/<li class="setup-step/g).length, 3)
  assert.equal(html.match(/setup-step done/g).length, 1)
  assert.match(html, /NVIDIA DLSS/)
  assert.doesNotMatch(setUpButton(html), / disabled/)
  s.tab = 'Runtimes'
  await s.setUp()
  assert.deepEqual(s.calls, ['runtimes', 'shaders'])
  assert.equal(s.tab, 'Play', 'the progress is there')
  assert.equal(s.settingUp, false)
})

test('setup stops without Direct3D, goes on without the others, and can be started again', async () => {
  const s = fixture({ failures: [{ id: 'agility', error: 'offline' }] })
  await s.setUp()
  assert.deepEqual(s.calls, ['runtimes'])
  s.failures = [{ id: 'xess', error: 'gone' }]
  await s.setUp()
  assert.deepEqual(s.calls, ['runtimes', 'runtimes', 'shaders'])
  assert.deepEqual(s.notices, ['xess'])
})

test('two clicks start one setup, and nothing starts beside another task', async () => {
  const s = fixture()
  await Promise.all([s.setUp(), s.setUp()])
  assert.deepEqual(s.calls, ['runtimes', 'shaders'])
  for (const busy of [{ runtimeBusy: true }, { modsBusy: true }, { updateInstalling: true }, { process: { active: true } }]) {
    const other = Object.assign(fixture(), busy)
    await other.setUp()
    assert.deepEqual(other.calls, [], JSON.stringify(busy))
  }
})

test('a card without DLSS gets its own upscaler, unless one was chosen', async () => {
  const s = fixture({ rtx: false })
  await s.setUp()
  assert.deepEqual(s.calls, [['upscaler', 'default'], 'runtimes', 'shaders'])
  const chosen = fixture({ rtx: false })
  chosen.upscaler = 'xess'
  await chosen.setUp()
  assert.deepEqual(chosen.calls, ['runtimes', 'shaders'])
})

test('the rendering method comes first, and each keeps its own settings', async () => {
  const s = fixture()
  const html = s.renderFirstRunSetup()
  assert.ok(html.indexOf('<method vibe-2.0>') > 0 && html.indexOf('<method') < html.indexOf('<li'))
  await s.switchMethod('translation')
  // What was changed before goes to the old method; a size the new one lacks is not kept.
  assert.deepEqual(JSON.parse(JSON.stringify(s.calls)), [['flush', 'vibe-2.0'], ['save', 'translation'], 'base_settings', ['save', 'translation'], 'settings', 'program_view'])
  assert.equal(s.config.launch.resolution, 'default')
  assert.equal(s.switching, false)
  s.process = { active: true }
  await s.switchMethod('vibe-2.0')
  assert.equal(s.config.launch.translationBase, 'translation', 'not while something runs')
  s.process = undefined
  s.saveFails = true
  await s.switchMethod('vibe-2.0')
  assert.equal(s.config.launch.translationBase, 'translation', 'nor when it could not be saved')
  assert.deepEqual([...s.notices], ['Error: no room'])
})

test('Native 2.0 keeps launch options of its own', async () => {
  const s = fixture()
  s.METHODS.push({ value: 'native-2.0', label: 'Native 2.0' })
  s.config.launch.skipIntro = true
  await s.switchMethod('native-2.0')
  assert.equal(s.config.launch.skipIntro, true, 'it begins with those of Native')
  s.config.launch.skipIntro = false
  await s.switchMethod('vibe-2.0')
  assert.equal(s.config.launch.skipIntro, true)
  assert.equal(s.config.launch.translationBase, 'vibe-2.0')
  await s.switchMethod('native-2.0')
  assert.equal(s.config.launch.skipIntro, false)
  assert.equal(s.config.launch.translationBase, 'native-2.0')
  // Native and Translation share theirs, as before.
  await s.switchMethod('vibe-2.0')
  s.config.launch.skipIntro = 'shared'
  await s.switchMethod('translation')
  assert.equal(s.config.launch.skipIntro, 'shared')
})

test('what must not be shared is said during setup and after it', () => {
  const s = fixture()
  for (const html of [s.renderFirstRunSetup(), s.renderProgram()]) {
    assert.match(html, /VIbe contains no game files\. You need a copy of the game that you own\./)
    assert.match(html, /VIbe\.exe and render\.pack are made on this PC .* Do not share them\./)
  }
})

test('missing programs are explained and cannot be started', async () => {
  const s = fixture({ program: { available: false, ready: false, folder: 'F:\\VIbe' } })
  for (const html of [s.renderFirstRunSetup(), s.renderProgram()]) {
    assert.ok(html.includes(esc("VIbe's own programs are missing. Run the VIbe setup again.")))
    assert.match(setUpButton(html), / disabled/)
  }
  await s.setUp()
  assert.deepEqual(s.calls, [])
})

test('the made program is removed only after a yes', async () => {
  const s = fixture({ program: { available: true, ready: true, folder: 'F:\\VIbe' } })
  assert.equal(s.needsSetup(), false)
  assert.match(setUpButton(s.renderProgram()), / hidden/)
  s.answer = false
  await s.removeProgram()
  assert.deepEqual(s.calls, [])
  s.answer = true
  await s.removeProgram()
  assert.deepEqual(s.calls, ['program_remove'])
  assert.equal(s.needsSetup(), true)
})

test('the page offers an update once there is one', () => {
  const draw = src.statements.find(node => ts.isFunctionDeclaration(node) && node.name?.text === 'drawLauncherUpdateCard')
  const s = Object.assign(fixture(), {
    vibeIcons: { downloads: '' }, boot: { appVersion: '2.0.0' }, setupBusy: null, updateChecking: false, updateInfo: undefined, formatBytes: String,
  })
  const card = { classList: { toggle() {} } }
  s.el = () => card
  new Script(ts.transpileModule(draw.getText(src), { compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.None } }).outputText).runInNewContext(s)
  for (const [latest, offered] of [['2.0.0', false], ['2.0.1', true]]) {
    s.updateInfo = { currentVersion: '2.0.0', latestVersion: latest, updateAvailable: offered }
    s.drawLauncherUpdateCard()
    assert.equal(/data-action="install-update"/.test(card.innerHTML), offered)
    assert.equal(/data-action="check-update"/.test(card.innerHTML), !offered)
  }
})
