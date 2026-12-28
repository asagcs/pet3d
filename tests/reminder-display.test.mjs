import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import ts from 'typescript'

const source = readFileSync(new URL('../src/reminderDisplay.ts', import.meta.url), 'utf8')
const js = ts.transpile(source, { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext })
const { reminderDisplay } = await import('data:text/javascript,' + encodeURIComponent(js))

const on = { enabled: true, running: true, nextAt: 126 }
test('switch status stays distinct from countdown and loading', () => {
  assert.equal(reminderDisplay().tone, 'loading')
  assert.equal(reminderDisplay(on, 1000).title, '已开启')
  assert.match(reminderDisplay(on, 1000).detail, /2:05/)
  assert.equal(reminderDisplay({ ...on, enabled: false, away: true }).title, '已关闭')
})

test('temporary pauses keep the switch on and display the reason', () => {
  for (const [key, reason] of [['away','离席'], ['fullscreen','全屏'], ['quietUntil','免打扰']]) {
    const result = reminderDisplay({ ...on, running: false, nextAt: null, [key]: 123 })
    assert.equal(result.tone, 'paused')
    assert.match(result.title, /已开启/)
    assert.ok(result.detail.includes(reason))
  }
})
