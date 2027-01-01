import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'

const controls = await import('../src/controls.ts')
const read = name => JSON.parse(readFileSync(new URL('../core/src/bases/' + name + '-settings.json', import.meta.url), 'utf8'))
// Native 2.0 has all of Native's settings, and more.
const [native, list] = [read('vibe-2.0'), read('native-2.0')]
const settings = new Map(list.map(def => [def.key, { ...def, choices: def.choices.map(([text]) => text) }]))
const values = key => controls.buttonsFor(settings.get(key))?.map(option => option.value)

test('a setting has buttons only for the values it has', () => {
  assert.deepEqual(values('upscaler'), ['default', 'off', 'dlss', 'fsr', 'xess'])
  assert.deepEqual(values('frame_generator'), ['default', 'dlss', 'fsr', 'xess'])
  assert.deepEqual(values('frame_generation'), ['default', '2x', '3x', '4x'])
  assert.deepEqual(values('reflex'), ['default', 'off', 'on', 'boost'])
  // More frame rates than buttons: all of them stand in a list.
  assert.equal(values('frame_rate'), undefined)
  assert.equal(values('output_size'), undefined)
  // Whatever has buttons, no value is out of reach.
  for (const def of settings.values()) {
    const buttons = controls.buttonsFor(def)
    if (!buttons) continue
    for (const button of buttons) assert.ok(button.value === 'default' || def.choices.includes(button.value), def.key)
    for (const choice of def.choices) {
      assert.ok(buttons.some(button => button.value === choice || button.matches?.includes(choice)), def.key + ' ' + choice)
    }
  }
})

test('every control on a page is one VIbe has', () => {
  const launch = new Set(controls.launchFields.map(field => field.key))
  for (const page of ['graphicsTabFields', 'postfxFields', 'worldFields', 'upscalingTabFields', 'advancedEngineFields', 'advancedOverrideFields', 'dualsenseFields', 'gameTabLaunchFields', 'launcherTabLaunchFields']) {
    for (const key of controls[page]) assert.ok(settings.has(key) || launch.has(key), page + ' ' + key)
  }
  for (const texts of ['friendlyDescriptions', 'segmentedTitleControls', 'titleSwitchOff']) {
    for (const key of Object.keys(controls[texts])) assert.ok(settings.has(key), texts + ' ' + key)
  }
  assert.deepEqual(controls.launchFields.find(field => field.key === 'dsInput').choices.map(([value]) => value), ['auto', 'native'])
})

test('Native 2.0 adds to the settings of Native and changes none', () => {
  const added = new Set(['field_of_view', 'distance_blur', 'bloom', 'colour_grading', 'texture_sharpness', 'volumetrics_raymarch_quality', 'mirage', 'menu_120_fps', 'bounced_light_detail'])
  assert.deepEqual(list.filter(def => !added.has(def.key)), native)
  assert.equal(list.length, native.length + added.size)
})

test('launch options are those the backend keeps', () => {
  const config = readFileSync(new URL('../core/src/config.rs', import.meta.url), 'utf8')
  const kept = config.match(/pub struct LaunchOptions \{(.*?)\n\}/s)[1]
  for (const { key } of controls.launchFields) {
    assert.ok(kept.includes('pub ' + key.replace(/[A-Z]/g, c => '_' + c.toLowerCase()) + ':'), key)
  }
})

test('every setting that is not experimental is on a page', () => {
  const placed = new Set([...controls.graphicsTabFields, ...controls.postfxFields, ...controls.worldFields, ...controls.upscalingTabFields, ...controls.advancedEngineFields])
  assert.deepEqual(list.filter(def => !def.advanced && !placed.has(def.key)).map(def => def.key), [])
})

test('the setup counts what it makes', async () => {
  const { ShaderStats } = await import('../src/shaderStats.ts')
  const stats = new ShaderStats()
  assert.ok(stats.ingest('  1024 of 37977 programs (2%), about 9 minutes left'))
  assert.deepEqual([stats.done, stats.total], [1024, 37977])
  assert.ok(!stats.ingest('  3 of 149 parts are there from before.'))
})
