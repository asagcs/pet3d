import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import ts from 'typescript'

const source = readFileSync(new URL('../src/reminderQueue.ts', import.meta.url), 'utf8')
const js = ts.transpile(source, { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext })
const { createReminderQueue } = await import('data:text/javascript,' + encodeURIComponent(js))

function fixture(t) {
  const timers = new Map()
  const shown = []
  globalThis.window = {
    setTimeout(fn, ms) { timers.set(fn, ms); return fn },
    clearTimeout(fn) { timers.delete(fn) },
  }
  t.after(() => { delete globalThis.window })
  const queue = createReminderQueue(
    (alert, ms) => shown.push([alert.text ?? alert.kind, ms]),
    () => shown.push('dismiss'),
  )
  function finish(ms) {
    assert.equal(timers.size, 1)
    const [[fn, duration]] = timers
    assert.equal(duration, ms)
    timers.delete(fn)
    fn()
  }
  return { queue, shown, finish, timers }
}

test('break and task receive their full time without overlap', t => {
  const { queue, shown, finish } = fixture(t)
  queue.enqueue({ kind: 'break' })
  queue.enqueue({ kind: 'task', text: '交报告' })
  assert.deepEqual(shown, [['break', 4300]])
  finish(4300)
  assert.deepEqual(shown[1], ['交报告', 6000])
  assert.ok(queue.active())
  finish(6000)
  assert.ok(!queue.active())
})

test('quiet clears current and pending alerts, next alert starts immediately', t => {
  const { queue, shown, finish, timers } = fixture(t)
  queue.enqueue({ kind: 'notice' })
  queue.enqueue({ kind: 'task', text: '旧任务' })
  queue.clear()
  queue.clear()
  assert.equal(timers.size, 0)
  assert.ok(!queue.active())
  queue.enqueue({ kind: 'task', text: '新任务' })
  finish(6000)
  assert.deepEqual(shown, [['notice', 3500], 'dismiss', ['新任务', 6000]])
})

test('consecutive tasks preserve their order and do not leave timers', t => {
  const { queue, shown, finish, timers } = fixture(t)
  for (const text of ['A','B','C']) queue.enqueue({ kind: 'task', text })
  for (let i = 0; i < 3; i++) finish(6000)
  assert.deepEqual(shown.map(entry => entry[0]), ['A','B','C'])
  assert.equal(timers.size, 0)
})
