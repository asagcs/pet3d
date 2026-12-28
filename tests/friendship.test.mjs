import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import ts from 'typescript'

const source = readFileSync(new URL('../src/assets/friendship.ts', import.meta.url), 'utf8')
const js = ts.transpile(source, { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext })
const { friendship } = await import('data:text/javascript,' + encodeURIComponent(js))

test('unlocks exactly one new line at each threshold', () => {
  for (const [index, points] of [1, 5, 15, 30, 60].entries()) {
    const before = friendship(points - 1)
    const after = friendship(points)
    assert.equal(before.next.points, points)
    assert.equal(before.lines.length, index)
    assert.equal(after.current.points, points)
    assert.deepEqual(after.lines, [...before.lines, after.current.line])
    assert.ok(after.current.line)
  }
})

test('progress is relative to each level and stays full after the last unlock', () => {
  assert.equal(friendship(0).fraction, 0)
  assert.equal(friendship(3).fraction, 0.5)
  assert.equal(friendship(60).fraction, 1)
  assert.deepEqual(friendship(500), friendship(60))
})
