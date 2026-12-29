import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'
import test from 'node:test'
import { LAUNCHER_LANGUAGES, setLanguage, t } from '../src/i18n.ts'
import { frameMaker, manyFrames, rtxSeries, runtimePlan, vendor } from '../src/runtimePlan.ts'

registerHooks({
  resolve(specifier, context, next) {
    return next(/^(\.\/locales\/|\.\/(controls|ui|i18n)$)/.test(specifier) ? specifier + '.ts' : specifier, context)
  },
})
const { renderDownloadsMods, renderMods, renderStore } = await import('../src/mods.ts')

function fixture() {
  return {
    folders: [{ path: 'mods', default: true }, { path: 'other', fromEnv: true }],
    mods: [
      { name: '<x>&.asi', enabled: true, path: 'mods/<x>&.asi', folder: 'mods', shadowed: true },
      { name: 'a.dll', enabled: true, path: 'other/a.dll', folder: 'other', conflict: true },
    ],
    warnings: ['<script>bad()</script>'],
    noMods: true,
    vise: { enabled: true, canToggle: false, pluginsDir: 'plugins', scriptsDir: 'scripts', watch: false,
      plugins: [{ name: 'vise-luau.asi', enabled: false }], scripts: [{ name: 'one.luau', enabled: true }] },
  }
}
const inputs = html => html.match(/<input[^>]*>/g) ?? []

test('Mods safely renders every language and keeps file actions tied to their original paths', async () => {
  globalThis.document = { documentElement: {} }
  for (const [language] of LAUNCHER_LANGUAGES.slice(1)) {
    await setLanguage(language)
    const html = renderMods(fixture(), 'other', false, false)
    assert.ok(html.includes(t('Native mods')))
    assert.ok(html.includes(t('Inactive')))
    assert.ok(html.includes(t('Live reload is off.')))
    assert.ok(html.includes('VIbe_NO_MODS=1'))
    assert.doesNotMatch(html, /<x>|<script>/)
    assert.match(html, /&lt;x&gt;&amp;\.asi/)
    const switches = inputs(html)
    assert.equal(switches.length, 6)
    assert.deepEqual(switches.map(s => s.includes(' disabled')), [true, false, true, true, false, false])
    const key = switches[1].match(/data-mod="([^"]+)"/)[1]
    assert.deepEqual(JSON.parse(decodeURIComponent(key)), { kind: 'file', path: 'mods/<x>&.asi' })
  }
  await setLanguage('en')
})

test('busy state prevents changes but leaves browsing and refresh available', () => {
  const list = fixture()
  const html = renderMods(list, 'other', false, true)
  assert.ok(inputs(html).every(input => input.includes(' disabled')))
  for (const kind of ['default', 'extra', 'plugins', 'scripts']) assert.ok(html.includes('id="mods-open-' + kind + '"'))
  assert.match(html, /data-action="mods-clear" disabled/)
  assert.match(html, /data-action="mods-browse" disabled/)
  assert.match(html, /data-action="mods-refresh">/)
  assert.match(renderMods({ ...list, vise: null, mods: [] }, '', false, false), /No native mods found/)
})

const packages = ['agility', 'dlss', 'dlss-int8', 'dlss-rr', 'streamline', 'fsr', 'xess']
  .map(id => ({ id, status: 'Verified' }))
const settings = { upscaler: 'default', generator: 'default', generation: 'off', int8: false, rr: 'off' }
const card = (gpu, vendorId, gb = 12) => ({ gpu, vendorId, vramBytes: gb * 2 ** 30 })
const planOf = (gpu, overrides) => runtimePlan(packages, gpu, { ...settings, ...overrides })
const wanted = (...of) => planOf(...of).recommended.map(p => p.id)
const rtx30 = card('NVIDIA GeForce RTX 3060', 0x10de), rtx40 = card('NVIDIA GeForce RTX 4070', 0x10de), rtx50 = card('NVIDIA GeForce RTX 5080', 0x10de)
const gtx = card('NVIDIA GeForce GTX 1080 Ti', 0x10de), amd = card('AMD Radeon RX 7800 XT', 0x1002), arc = card('Intel(R) Arc(TM) B580', 0x8086)
test('each card is recommended the best runtimes for it and no others', () => {
  for (const name of ['NVIDIA GeForce RTX 2070 SUPER', 'NVIDIA GeForce RTX 3060 Laptop GPU']) {
    assert.deepEqual(wanted(card(name, 0x10de)), ['agility', 'dlss', 'dlss-int8', 'streamline'])
  }
  for (const name of ['NVIDIA GeForce RTX 4070', 'NVIDIA GeForce RTX 5070 Ti', 'NVIDIA RTX A4000']) {
    assert.deepEqual(wanted(card(name, 0x10de)), ['agility', 'dlss', 'streamline'], name)
  }
  assert.deepEqual(wanted(gtx), ['agility', 'fsr'])
  assert.deepEqual(wanted(amd), ['agility', 'fsr'])
  assert.deepEqual(wanted(arc), ['agility', 'xess'])
  assert.deepEqual(wanted(arc, { upscaler: 'fsr' }), ['agility', 'xess', 'fsr'])
  // Until the card is known nothing is guessed.
  assert.deepEqual(wanted(undefined, { generation: '2x' }), ['agility'])
})
test('what the settings use is added, unless the card has no use for it', () => {
  assert.deepEqual(wanted(rtx40, { rr: 'on' }), ['agility', 'dlss', 'streamline', 'dlss-rr'])
  assert.deepEqual(wanted(rtx40, { generation: '2x', generator: 'fsr' }), ['agility', 'dlss', 'streamline', 'fsr'])
  assert.deepEqual(wanted(rtx40, { upscaler: 'xess' }), ['agility', 'dlss', 'streamline', 'xess'])
  assert.deepEqual(wanted(amd, { upscaler: 'dlss', generator: 'dlss', generation: '2x', int8: true, rr: 'on' }), ['agility', 'fsr'])
  assert.deepEqual(wanted(amd, { upscaler: 'xess' }), ['agility', 'fsr', 'xess'])
  const { tags, recommended, optional, others } = planOf(rtx50)
  assert.deepEqual([tags.get('dlss-rr'), tags.get('dlss-int8'), tags.get('fsr')], ['optional', 'unsuited', 'optional'])
  assert.equal(recommended.length + optional.length + others.length, packages.length)
})
test('Auto generates frames with the maker of the upscaler', () => {
  for (const generator of ['default', 'auto']) {
    assert.equal(frameMaker(rtx40, { generator }), 'dlss')
    assert.equal(frameMaker(amd, { generator }), 'fsr')
    assert.equal(frameMaker(arc, { generator }), 'xess')
  }
  assert.equal(frameMaker(rtx40, { generator: 'xess' }), 'xess')
  assert.deepEqual([[rtx50, 'dlss'], [rtx40, 'dlss'], [rtx30, 'dlss'], [rtx50, 'fsr'], [rtx50, 'xess'], [arc, 'xess']].map(([gpu, by]) => manyFrames(gpu, by)), [true, false, false, false, false, true])
})
test('only what the settings use and this PC lacks is asked for', () => {
  const none = packages.map(p => ({ ...p, status: 'Missing' }))
  const absent = overrides => runtimePlan(none, amd, { ...settings, ...overrides }).absent.map(p => p.id)
  assert.deepEqual(absent({ upscaler: 'xess', generator: 'fsr', generation: '2x' }), ['fsr', 'xess'])
  assert.deepEqual(absent({ upscaler: 'off' }), [])
})
test('the maker and the series of a card', () => {
  assert.equal(vendor({ vendorId: 0x1002, gpu: 'NVIDIA' }), 'amd')
  assert.equal(vendor({ gpu: 'Intel Arc' }), 'intel')
  assert.equal(vendor(), 'unknown')
  const series = gpu => rtxSeries({ gpu, vendorId: 0x10de })
  assert.deepEqual(['NVIDIA GeForce RTX 3060', 'NVIDIA GeForce RTX 5070 Ti', 'NVIDIA RTX A4000', 'NVIDIA GeForce GTX 1660'].map(series), [30, 50, 0, null])
})
test('an installed package with a mismatched hash still needs repair', () => {
  const altered = packages.map(p => ({ ...p, status: p.id === 'fsr' ? 'Installed' : p.id === 'xess' ? 'Missing' : p.status }))
  const plan = runtimePlan(altered, { vendorId: 0x1002 }, settings)
  assert.deepEqual(plan.pending.map(p => p.id), ['fsr'])
  assert.equal(plan.verified, 1)
})

const item = (more = {}) => ({
  id: 'a-mod', name: 'A mod', author: 'Someone', summary: 'Does something', repo: 'someone/a-mod', needs: [], provides: null,
  installed: null, latest: '1.0', published: '2026-12-01T00:00:00Z', notes: null, update: false, present: false, missing: [], conflicts: [],
  category: 'fun', manual: false, unreleased: false, gone: false, ...more,
})
const storeOf = (...mods) => ({
  catalog: '', found: true, ready: true, components: [item({ id: 'vise', name: 'VISE', provides: 'vise', category: '' })], mods,
  categories: ['vibe', 'menus', 'multiplayer', 'hooks', 'graphics', 'fixes', 'fun', 'other'], listed: 1, warnings: [],
})

test('the store shows the list’s categories without launchers', () => {
  const html = renderStore(storeOf(item()), '', null, undefined, false, false, 'fun')
  for (const label of ['Mod Menus', 'Multiplayer', 'Script Hooks', 'Graphics', 'Fixes', 'Fun', 'Other']) assert.ok(html.includes(label), label)
  assert.ok(!/launchers/i.test(html))
  assert.match(html, /id="store-install-a-mod"/)
})

test('names from the list are text, never markup', () => {
  const html = renderStore(storeOf(item({ name: '<img src=x onerror=1>', summary: '"><script>', author: '<b>' })), '', null, undefined, false, false, 'fun')
  assert.ok(!html.includes('<img src=x') && !html.includes('<script>') && !html.includes('<b>'))
})

test('a mod with its own setup only opens its page', () => {
  const html = renderStore(storeOf(item({ manual: true })), '', null, undefined, false, false, 'fun')
  assert.match(html, /data-action="store-page"/)
  assert.ok(!html.includes('data-action="store-install"'))
})

test('an installed mod that left the list can still be removed', () => {
  const html = renderDownloadsMods(storeOf(item({ installed: '1.0', manual: true, gone: true, category: '' })), null, undefined, false, false)
  assert.match(html, /data-action="store-remove"/)
  assert.ok(!html.includes('data-action="store-page" data-store-id="a-mod"'))
})

test('an unreadable list says so', () => {
  assert.match(renderStore(storeOf(), '', null, undefined, false, false, 'fun'), /mod list could not be read/)
})

test('the store says when native mods are turned off', () => {
  const page = off => renderStore(storeOf(item()), '', null, undefined, false, false, 'fun', off)
  assert.match(page(true), /Native mods are turned off/)
  assert.doesNotMatch(page(false), /Native mods are turned off/)
})

test('VIbe’s own projects are in a tab of their own', () => {
  const own = item({ id: 'thing', name: 'Thing', category: 'vibe', latest: null, published: null, unreleased: true })
  const page = category => renderStore(storeOf(item(), own), '', null, undefined, false, false, category)
  assert.match(page('vibe'), /id="store-category-vibe"[^>]*aria-selected="true">VIbe /)
  assert.match(page('vibe'), /store-card-thing/)
  assert.doesNotMatch(page('vibe'), /store-card-a-mod/)
  assert.doesNotMatch(page('fun'), /store-card-thing/)
  // Without a release there is only its page.
  assert.match(page('vibe'), /Code only, no download yet/)
  assert.doesNotMatch(page('vibe'), /store-install-thing/)
  // One that needs another of them says which, and waits for it.
  const both = missing => renderStore(storeOf(item({ id: 'b', name: 'The other', category: 'vibe' }), item({ category: 'vibe', needs: ['b'], missing })), '', null, undefined, false, false, 'vibe')
  assert.match(both(['b']), /id="store-install-a-mod"[^>]* disabled title="Needs The other first"/)
  assert.doesNotMatch(both([]), /id="store-install-a-mod"[^>]* disabled/)
  const released = renderStore(storeOf(item({ id: 'thing', category: 'vibe' })), '', null, undefined, false, false, 'vibe')
  assert.match(released, /id="store-install-thing"/)
})
