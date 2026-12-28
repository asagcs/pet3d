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

test('lunch and off-hours use backend pause reasons', () => {
  const lunch = reminderDisplay({ ...on, running: false, nextAt: null, pauseReason: 'lunch', nextBoundary: 2000 }, 1000)
  assert.match(lunch.title, /午休至/)
  const off = reminderDisplay({ ...on, running: false, nextAt: null, pauseReason: 'offHours', nextBoundary: 3000 }, 1000)
  assert.match(off.detail, /非工作时段/)
})

test('a manual break hides stale deadlines and preserves the switch', () => {
  for (const enabled of [true, false]) {
    const display = reminderDisplay({ ...on, enabled, resting: true }, 1000)
    assert.equal(display.title, enabled ? '已开启' : '已关闭')
    assert.match(display.detail, /休息中/)
    assert.doesNotMatch(display.detail, /2:05/)
  }
})
