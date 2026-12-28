import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import ts from 'typescript'

const read = path => readFileSync(new URL(path, import.meta.url), 'utf8')
const source = read('../src/live2d/reactions.ts')
const js = ts.transpile(source, { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext })
const { FaceSequence, clickReaction, reactions } = await import('data:text/javascript,' + encodeURIComponent(js))

test('the release and frontend models contain all reaction cues', () => {
  for (const root of ['../public/', '../src-tauri/assets/']) {
    const dir = root + 'live2d/models/Mao/'
    const model = JSON.parse(read(dir + 'Mao.model3.json')).FileReferences
    const faces = new Map(model.Expressions.map(e => [e.Name, e.File]))
    for (const cue of Object.values(reactions)) {
      const clip = JSON.parse(read(dir + model.Motions.TapBody[cue.motion].File))
      assert.ok(clip.Meta.Duration > 0)
      for (const face of [cue.face, cue.soften?.[1], 'exp_01'].filter(Boolean)) {
        assert.ok(JSON.parse(read(dir + faces.get(face))).Parameters.length)
      }
      if (cue.soften) assert.ok(cue.soften[0] < cue.duration)
    }
  }
  assert.notEqual(reactions.remind.motion, reactions.finish.motion)
})

test('tap milestones override both head and body hits', () => {
  assert.equal(clickReaction(true, null), 'tap_head')
  assert.equal(clickReaction(false, null), 'click_happy')
  for (const head of [true, false]) {
    assert.equal(clickReaction(head, 'again'), 'tap_head')
    assert.equal(clickReaction(head, 'more'), 'click_annoyed')
  }
})

test('interrupting a reaction cancels all previous face changes', t => {
  const timers = new Map()
  const shown = []
  globalThis.window = {
    setTimeout(fn, ms) { timers.set(fn, ms); return fn },
    clearTimeout(fn) { timers.delete(fn) },
  }
  t.after(() => { delete globalThis.window })
  const faces = new FaceSequence(face => shown.push(face))
  faces.react('tap_head')
  faces.react('remind')
  assert.deepEqual([...timers.values()], [1500, 4300])
  for (const fn of timers.keys()) fn()
  assert.deepEqual(shown, ['exp_06', 'exp_07', 'exp_04', 'exp_01'])
  faces.react('finish')
  faces.start('exp_03')
  assert.equal(timers.size, 0)
  faces.react('click_annoyed')
  faces.cancel()
  assert.equal(timers.size, 0)
})
