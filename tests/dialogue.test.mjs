import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import ts from 'typescript'

const read = file => readFileSync(new URL('../src/assets/' + file, import.meta.url), 'utf8')
const daily = JSON.parse(read('dialogues.json'))
const flirty = JSON.parse(read('flirty.json'))
const source = read('dialogue.ts')
  .replace("import daily from './dialogues.json'", 'const daily = ' + JSON.stringify(daily))
  .replace("import flirty from './flirty.json'", 'const flirty = ' + JSON.stringify(flirty))
const js = ts.transpile(source, { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext })
const { createDialogue } = await import('data:text/javascript,' + encodeURIComponent(js))

test('flirty scenes contain short and unique lines', () => {
  assert.deepEqual(Object.keys(flirty).sort(), Object.keys(daily).sort())
  const all = Object.values(flirty).flat()
  assert.equal(new Set(all).size, all.length)
  for (const line of all) assert.ok(line.length > 0 && line.length <= 20, line)
})

test('every scene cycles independently without repeating across refills', () => {
  const pick = createDialogue(() => true, pool => pool)
  for (const [scene, pool] of Object.entries(flirty)) {
    const round = pool.map(() => pick(scene))
    assert.deepEqual(new Set(round), new Set(pool))
    assert.notEqual(pick(scene), round.at(-1))
  }
})

test('style changes and friendship unlocks apply immediately', () => {
  let enabled = true
  let extra = []
  const pick = createDialogue(() => enabled, pool => [...pool, ...extra])
  assert.ok(flirty.whisper.includes(pick('whisper')))
  enabled = false
  assert.ok(daily.whisper.includes(pick('whisper')))
  pick('click')
  extra = ['新台词']
  const lines = Array.from({length: daily.click.length + 1}, () => pick('click'))
  assert.deepEqual(new Set(lines), new Set([...daily.click, ...extra]))
})
