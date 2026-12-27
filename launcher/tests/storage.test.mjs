import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { setImmediate as tick } from 'node:timers/promises'
import { runInNewContext } from 'node:vm'
import ts from 'typescript'

// The clean-up and saves pages against deferred IPC, without Tauri.
const source = readFileSync(new URL('../src/storage.ts', import.meta.url), 'utf8')
const code = ts.transpileModule(source, { compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.CommonJS } }).outputText

const text = (key, ...args) => key.replace(/\{(\d)\}/g, (_, i) => args[i])

function fixture() {
  const requests = [], notices = [], asked = []
  const exports = {}
  const modules = {
    '@tauri-apps/api/core': {
      invoke(command, args) {
        const request = Promise.withResolvers()
        requests.push({ command, args, ...request })
        return request.promise
      },
    },
    './controls': { icons: {} },
    './i18n': { t: text, getLanguage: () => 'en' },
    './ui': { esc: s => String(s).replace(/[&<>"]/g, c => `&#${c.charCodeAt(0)};`) },
  }
  runInNewContext(code, { exports, require: name => modules[name] })
  const s = { cache: 'C:/cache', data: 'C:/data', busy: false, editing: false, answer: true, renders: 0, requests, notices, asked }
  s.storage = new exports.Storage({
    cacheDir: () => s.cache, dataDir: () => s.data, render: () => { s.renders++ },
    notice: (message, error = false) => notices.push([String(message), error]),
    busy: () => s.busy, editing: () => s.editing,
    confirm: async (...args) => { asked.push(args); return s.answer },
    formatBytes: n => `${n} B`,
  })
  s.press = (storage, data = {}) => s.storage.act({ dataset: { storage, ...data } })
  return s
}

const amount = (files, bytes) => ({ files, bytes })
const usage = amount(12, 120)
const button = (html, id) => html.match(new RegExp(`<button[^>]*(?:id|data-storage)="${id}"[^>]*>`))[0]

test('the cache is measured once, and its button follows what there is to delete', async () => {
  const s = fixture()
  assert.match(s.storage.renderCache(), /Measuring the cache/)
  s.storage.renderCache()
  assert.equal(s.requests.length, 1)
  assert.deepEqual({ ...s.requests[0].args }, { cacheDir: 'C:/cache' })
  s.requests[0].resolve(usage)
  await tick()
  let html = s.storage.renderCache()
  assert.match(html, /In use: 120 B \(12 files\)/)
  assert.doesNotMatch(button(html, 'cache-clean-all'), /disabled/)
  s.busy = true
  html = s.storage.renderCache()
  assert.match(button(html, 'cache-clean-all'), /disabled/)
  s.busy = false
  s.storage.forget()
  s.storage.renderCache()
  s.requests[1].resolve(amount(0, 0))
  await tick()
  html = s.storage.renderCache()
  assert.match(html, /The cache is empty/)
  assert.match(button(html, 'cache-clean-all'), /disabled/)
})

test('nothing is deleted without a yes, and the size shown is the size asked about', async () => {
  const s = fixture()
  s.storage.renderCache()
  s.requests[0].resolve(usage)
  await tick()
  s.answer = false
  await s.press('cache-everything')
  assert.equal(s.requests.length, 1)
  assert.match(s.asked[0][1], /120 B/)
  s.answer = true
  const done = s.press('cache-everything')
  await tick()
  assert.match(s.asked[1][1], /120 B/)
  assert.deepEqual({ command: s.requests[1].command, ...s.requests[1].args }, { command: 'cache_clean', cacheDir: 'C:/cache' })
  s.requests[1].resolve({ deleted: amount(3, 30), kept: 1 })
  await done
  assert.deepEqual(s.notices, [['Deleted 30 B (3 files). 1 files were in use and kept.', false]])
  s.storage.renderCache()
  assert.equal(s.requests.at(-1).command, 'cache_usage')
})

test('an answer for a folder that was changed meanwhile is dropped', async () => {
  const s = fixture()
  s.storage.renderCache()
  s.cache = 'D:/other'
  s.storage.renderCache()
  s.requests[0].resolve(usage)
  await tick()
  assert.match(s.storage.renderCache(), /Measuring the cache/)
  s.requests[1].reject('gone')
  await tick()
  assert.deepEqual(s.notices, [['gone', true]])
  s.storage.renderCache()
  assert.equal(s.requests.length, 2, 'a failure is not asked for again by itself')
})

const slot = { name: 'SARC0001', title: '<b>A test save</b>', path: 'C:/data/x', saved: 1 }
const backup = { id: 'saves-backup-1', path: 'p', made: 2, bytes: 9, slots: [slot], saveGarage: false, restorable: true }
const foreign = { ...backup, id: 'theirs', saveGarage: true, restorable: false }

test('saves and both kinds of backup are listed, and changes ask first', async () => {
  const s = fixture()
  s.storage.renderSaves()
  s.requests[0].resolve({ path: 'C:/data/saves', bytes: 1, slots: [slot], backups: [backup, foreign] })
  await tick()
  const html = s.storage.renderSaves()
  assert.ok(!html.includes('<b>') && html.includes('VIbe backup') && html.includes('Save Garage backup'))
  assert.match(html, /data-storage="backup-restore" data-id="theirs" data-garage="1" disabled/)
  assert.match(html, /data-storage="backup-restore" data-id="saves-backup-1" data-garage="">/)
  s.answer = false
  await s.press('backup-delete', { id: 'saves-backup-1', garage: '' })
  await s.press('save-delete', { path: slot.path })
  await s.press('backup-restore', { id: 'saves-backup-1', garage: '' })
  assert.deepEqual([s.requests.length, s.asked.length], [1, 3])
  s.answer = true
  const done = s.press('backup-delete', { id: 'theirs', garage: '1' })
  await tick()
  assert.deepEqual({ ...s.requests[1].args }, { dataDir: 'C:/data', id: 'theirs', saveGarage: true })
  s.requests[1].reject('in use')
  await done
  assert.deepEqual(s.notices, [['in use', true]])
})

test('nothing can be changed while Save Garage has the saves open', async () => {
  const s = fixture()
  s.storage.renderSaves()
  s.requests[0].resolve({ path: 'p', bytes: 1, slots: [slot], backups: [backup] })
  await tick()
  s.editing = true
  const html = s.storage.renderSaves()
  for (const action of ['back-up', 'save-delete', 'backup-restore', 'backup-delete']) assert.match(button(html, action), /disabled/, action)
  assert.match(html, /Close the game and Save Garage/)
})
