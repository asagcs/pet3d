import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import ts from 'typescript'

const source = readFileSync(new URL('../src/assets/achievements.ts', import.meta.url), 'utf8')
const js = ts.transpile(source, { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext })
const { achievementCopy, rewardGreetings, visibleRewards, unlockMessage, createDeferredNotice } =
  await import('data:text/javascript,' + encodeURIComponent(js))

const item = (id, reward, unlocked = true, enabled = true) => ({
  id, reward, current: unlocked ? 1 : 0, target: 1, unlockedAt: unlocked ? '2026-01-01T00:00:00Z' : null, enabled,
})

test('every backend achievement has display copy', () => {
  const rust = readFileSync(new URL('../src-tauri/src/achievements.rs', import.meta.url), 'utf8')
  const ids = [...rust.matchAll(/id: "([a-z_]+)"/g)].map(m => m[1])
  assert.deepEqual(ids.sort(), Object.keys(achievementCopy).sort())
  for (const line of Object.values(rewardGreetings.flirty)) assert.ok(line.length <= 20)
})

test('rewards follow unlock, toggle and character support', () => {
  const list = [item('first_break', 'badge'), item('five_breaks', 'greeting', true, false), item('three_days', 'title', false)]
  assert.deepEqual([...visibleRewards(list)], ['badge'])
  assert.deepEqual([...visibleRewards(list, ['title'])], [])
  assert.deepEqual([...visibleRewards(list, ['badge'])], ['badge'])
})

test('multiple unlocks merge into one verified message', () => {
  const list = [item('first_break', 'badge'), item('five_breaks', 'greeting'), item('three_days', 'title', false)]
  assert.equal(unlockMessage(['first_break'], list), '解锁成就「起身第一步」')
  assert.equal(unlockMessage(['first_break', 'five_breaks', 'three_days'], list), '解锁 2 项成就：起身第一步、五次小憩')
  assert.equal(unlockMessage(['three_days'], list), '')
})

test('achievement notices wait until reminders finish', t => {
  const timers = new Map()
  globalThis.window = { setTimeout(fn) { timers.set(fn, fn); return fn } }
  const original = globalThis.clearTimeout
  globalThis.clearTimeout = fn => timers.delete(fn)
  t.after(() => { delete globalThis.window; globalThis.clearTimeout = original })
  const tick = () => { const [fn] = timers.keys(); timers.delete(fn); fn() }
  let busy = true
  const shown = []
  const notice = createDeferredNotice(() => busy, text => shown.push(text))
  notice.push('A')
  notice.push('B')
  tick()
  assert.deepEqual(shown, [])
  busy = false
  tick()
  assert.deepEqual(shown, ['A；B'])
  notice.push('C')
  notice.clear()
  assert.equal(timers.size, 0)
})
