import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import ts from 'typescript'

function loadTs(rel) {
  const source = readFileSync(new URL(rel, import.meta.url), 'utf8')
  const code = ts.transpile(source, { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.CommonJS })
  const exports = {}
  new Function('require', 'exports', code)(() => ({}), exports)
  return exports
}

function fixture(name) {
  const source = readFileSync(new URL('../src/composables/' + name + '.ts', import.meta.url), 'utf8')
  const code = ts.transpile(source, { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.CommonJS })
  let cleanup
  let pending
  const hooks = { ref: value => ({ value }), onUnmounted: fn => { cleanup = fn } }
  const mood = loadTs('../src/assets/mood.ts')
  const clock = { setTimeout(fn, ms) { pending = { fn, ms }; return pending } }
  const cancel = id => { if (id === pending) pending = undefined }
  const exports = {}
  new Function('require', 'exports', 'window', 'clearTimeout', code)(id => id.includes('mood') ? mood : hooks, exports, clock, cancel)
  return {
    use: exports[name],
    pending: () => pending,
    fire(ms) {
      assert.equal(pending.ms, ms)
      const task = pending
      pending = undefined
      task.fn()
    },
    empty: () => assert.equal(pending, undefined),
    dispose: () => cleanup(),
  }
}

test('hover stops on leave, click, drag and disposal', () => {
  const clock = fixture('useHoverMenu')
  let blocked = false
  const menu = clock.use(() => blocked)
  menu.enter({ buttons: 1 })
  clock.empty()
  menu.enter({ buttons: 0 })
  menu.close()
  clock.empty()
  menu.enter({ buttons: 0 })
  blocked = true
  clock.fire(850)
  assert.equal(menu.open.value, false)
  blocked = false
  menu.enter({ buttons: 0 })
  clock.fire(850)
  assert.equal(menu.open.value, true)
  clock.dispose()
  assert.equal(menu.open.value, false)
})

test('personality switches immediately, mood expires and timers are cleaned up', () => {
  const clock = fixture('usePetMood')
  let style = 'gentle'
  const pools = {
    gentle: { head: ['好暖和呀。', '把好心情分你一半。'], click: ['我在，慢慢来。'], whisper: ['今天已经很努力了。'] },
    proud: { click: ['哼，总算想起我了。'], whisper: ['才没有一直在等你呢。'] },
  }
  const { line, mood, apply, preview } = clock.use(() => style, scene => (pools[style] || {})[scene]?.[0] || 'base-' + scene)
  apply('head')
  assert.equal(mood.value, '害羞')
  assert.equal(preview('head'), '好暖和呀。')
  assert.equal(mood.value, '害羞')
  const stale = clock.pending()
  style = 'proud'
  apply('click')
  stale.fn()
  assert.match(line('click'), /哼|想我/)
  assert.equal(mood.value, '开心')
  clock.fire(45000)
  assert.equal(mood.value, '')
  style = ''
  assert.equal(line('whisper'), 'base-whisper')
  clock.dispose()
  clock.empty()
})
