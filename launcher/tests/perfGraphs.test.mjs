import assert from 'node:assert/strict'
import test from 'node:test'
import { PerfHistory, parseUsage } from '../src/perfGraphs.ts'

test('the layer usage line parses into the graph figures', () => {
  const line = '2026-12-12T21:00:00Z  INFO VIbe_gpu::overlay::perf: usage: cpu 22.4% pc 48.0%, gpu 91.2%, ram 7.21 / 31.93 GB, vram 9.40 / 11.20 GB'
  assert.deepEqual(parseUsage(line), { cpu: 22.4, pc: 48, gpu: 91.2, ramGb: 7.21, ramTotalGb: 31.93, vramGb: 9.4, vramBudgetGb: 11.2 })
  assert.equal(parseUsage('42.0 fps, 23.8 ms/frame'), null)
})

test('history keeps three minutes and drops stale usage', () => {
  const h = new PerfHistory()
  h.noteUsage(parseUsage('usage: cpu 1% pc 2%, gpu 3%, ram 1 / 2 GB, vram 1 / 2 GB'))
  for (let i = 0; i < 200; i++) h.tick(60, 16.7)
  assert.equal(h.samples.length, 180)
  assert.equal(h.samples.at(-1).usage.gpu, 3)
  h.latestAt -= 10_000
  h.tick(60, 16.7)
  assert.equal(h.samples.at(-1).usage, null)
})
