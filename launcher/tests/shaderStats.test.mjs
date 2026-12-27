import assert from 'node:assert/strict'
import test from 'node:test'
import { ShaderStats } from '../src/shaderStats.ts'

test('a finished setup reports all it made', () => {
  const stats = new ShaderStats()
  assert.ok(stats.ingest('  16 of 400 programs (4%), about a minute left'))
  assert.ok(stats.ingest('  400 of 400 programs (100%), about a minute left'))
  assert.equal(stats.summary(false), 'Setup finished · Processed 400 / 400')
  assert.equal(stats.summary(false, text => '[' + text + ']', 'en'), '[Setup finished] · [Processed] 400 / 400')
})

test('partial and interrupted runs retain progress without inventing counts', () => {
  const stats = new ShaderStats()
  stats.ingest('2 of 5 programs (40%), about a minute left')
  assert.equal(stats.summary(false), 'Setup incomplete · Processed 2 / 5')
  stats.ingest('5 of 5 programs (100%), about a minute left')
  assert.equal(stats.summary(true), 'Setup incomplete · Processed 5 / 5')
  assert.equal(new ShaderStats().summary(true), 'Setup incomplete')
})

test('other lines are not counts', () => {
  const stats = new ShaderStats()
  for (const line of ['', 'PROGRESS 2/5', '3 of 149 parts are there from before.', 'read 2 of 5 programs (40%)']) assert.ok(!stats.ingest(line), line)
  assert.equal(stats.done, null)
})
