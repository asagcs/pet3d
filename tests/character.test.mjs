import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import ts from 'typescript'

const source = readFileSync(new URL('../src/live2d/character.ts', import.meta.url), 'utf8')
  .replace("import type { CharacterView, MotionRef } from '../api/types'", '')
const js = ts.transpile(source, { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext })
const { BUILTIN_CHARACTER, resolveMotion, resolveFace, availableActions, createSwitchGate } =
  await import('data:text/javascript,' + encodeURIComponent(js))

test('missing actions fall back to idle mapping', () => {
  const guest = {
    ...BUILTIN_CHARACTER,
    id: 'guest',
    motions: { idle: { group: 'Idle', index: 0 } },
    faces: {},
  }
  assert.deepEqual(resolveMotion(guest, 'tap_head'), { group: 'Idle', index: 0 })
  assert.equal(resolveFace(guest, 'remind'), '')
  assert.deepEqual(availableActions(guest), ['idle'])
})

test('only the latest switch request can commit', () => {
  const gate = createSwitchGate()
  const first = gate.begin()
  const second = gate.begin()
  assert.equal(gate.accept(first), false)
  assert.equal(gate.commit('b', first), false)
  assert.equal(gate.commit('c', second), true)
  assert.equal(gate.current(), 'c')
  gate.cancel()
  assert.equal(gate.accept(second), false)
})
