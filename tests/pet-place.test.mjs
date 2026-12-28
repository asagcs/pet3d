import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import ts from 'typescript'

function load(name) {
  const source = readFileSync(new URL('../src/' + name + '.ts', import.meta.url), 'utf8')
  const code = ts.transpile(source, { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.CommonJS })
  const exports = {}
  new Function('exports', code)(exports)
  return exports
}

test('opacity stays in range and snaps to five percent', () => {
  const { clampOpacity } = load('petPlace')
  assert.equal(clampOpacity(0.12), 0.3)
  assert.equal(clampOpacity(1.4), 1)
  assert.equal(clampOpacity(0.83), 0.85)
  assert.equal(clampOpacity(Number.NaN), 1)
})

test('lock keeps dodge preference and explains the pause', () => {
  const { dodgeHint } = load('petPlace')
  assert.match(dodgeHint({ dodge: true, clickThrough: true, positionLocked: true }), /锁定/)
  assert.match(dodgeHint({ dodge: true, clickThrough: false, positionLocked: false }), /穿透/)
})

test('drag save uses physical pixels and no longer snaps negative coords', () => {
  const source = readFileSync(new URL('../src/composables/usePetDrag.ts', import.meta.url), 'utf8')
  assert.match(source, /outerPosition\(\)/)
  assert.match(source, /petSavePosition\(pos\.x, pos\.y\)/)
  assert.doesNotMatch(source, /x < -20/)
  assert.doesNotMatch(source, /LogicalPosition/)
})
