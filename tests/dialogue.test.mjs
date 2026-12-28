import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import ts from 'typescript'

const read = file => readFileSync(new URL('../src/assets/' + file, import.meta.url), 'utf8')
const daily = JSON.parse(read('dialogues.json'))
const flirty = JSON.parse(read('flirty.json'))
const gentle = JSON.parse(read('gentle.json'))
const proud = JSON.parse(read('proud.json'))
const packs = { daily, flirty, gentle, proud }
const moodJs = ts.transpile(read('mood.ts'), { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext })
const dialogueJs = ts.transpile(
  read('dialogue.ts')
    .replace("import daily from './dialogues.json'", 'const daily = ' + JSON.stringify(daily))
    .replace("import flirty from './flirty.json'", 'const flirty = ' + JSON.stringify(flirty))
    .replace("import gentle from './gentle.json'", 'const gentle = ' + JSON.stringify(gentle))
    .replace("import proud from './proud.json'", 'const proud = ' + JSON.stringify(proud))
    .replace("import { resolvePersonality } from './mood'", ''),
  { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext },
)
const {
  createDialogue, linesFor, previewLine, decideMood, resolvePersonality,
} = await import('data:text/javascript,' + encodeURIComponent(moodJs + '\n' + dialogueJs))

const scenes = Object.keys(daily).sort()
const personalities = ['flirty', 'daily', 'gentle', 'proud']

test('every personality covers the same scene keys', () => {
  for (const pack of [flirty, gentle, proud]) {
    assert.deepEqual(Object.keys(pack).sort(), scenes)
  }
})

test('four personalities can play every scene without mixing packs', () => {
  const flirtyLines = new Set(Object.values(flirty).flat())
  for (const personality of personalities) {
    const pick = createDialogue(() => personality, pool => pool)
    for (const scene of scenes) {
      const line = pick(scene)
      assert.ok(packs[personality][scene].includes(line), personality + ':' + scene + ':' + line)
      if (personality !== 'flirty') assert.equal(flirtyLines.has(line), false, line)
    }
  }
})

test('flirty scenes contain short and unique lines', () => {
  const all = Object.values(flirty).flat()
  assert.equal(new Set(all).size, all.length)
  for (const line of all) assert.ok(line.length > 0 && line.length <= 20, line)
})

test('missing scenes fall back to daily then a generic line', () => {
  assert.deepEqual(linesFor('gentle', 'missing'), ['我在这儿。'])
  assert.equal(linesFor('unknown', 'click')[0], daily.click[0])
})

test('every scene cycles independently without repeating across refills', () => {
  const pick = createDialogue(() => 'flirty', pool => pool)
  for (const [scene, pool] of Object.entries(flirty)) {
    const round = pool.map(() => pick(scene))
    assert.deepEqual(new Set(round), new Set(pool))
    if (pool.length > 1) assert.notEqual(pick(scene), round.at(-1))
  }
})

test('style changes and friendship unlocks apply immediately', () => {
  let style = 'flirty'
  let extra = []
  const pick = createDialogue(() => style, pool => [...pool, ...extra])
  assert.ok(flirty.whisper.includes(pick('whisper')))
  style = 'daily'
  assert.ok(daily.whisper.includes(pick('whisper')))
  pick('click')
  extra = ['新台词']
  const lines = Array.from({ length: daily.click.length + 1 }, () => pick('click'))
  assert.deepEqual(new Set(lines), new Set([...daily.click, ...extra]))
})

test('reward greetings join only the greeting pools', () => {
  const pick = createDialogue(() => 'daily', pool => pool, () => '奖励问候')
  const seen = new Set([pick('morning'), pick('morning')])
  assert.deepEqual(seen, new Set([...daily.morning, '奖励问候']))
  assert.ok(daily.noon.includes(pick('noon')))
})

test('mood decisions stay independent from preview text', () => {
  const head = decideMood({
    scene: 'head', lastMood: '', now: 1, characterId: 'mao', personality: 'gentle',
    availableActions: ['tap_head', 'idle'],
  })
  assert.equal(head.mood, '害羞')
  assert.equal(head.action, 'tap_head')
  const missing = decideMood({
    scene: 'remind', lastMood: '开心', now: 1, characterId: 'mao', personality: 'daily',
    availableActions: ['idle'],
  })
  assert.equal(missing.action, 'idle')
  assert.equal(resolvePersonality('', true), 'flirty')
  assert.equal(resolvePersonality('', false), 'daily')
  assert.ok(daily.click.includes(previewLine('daily', false, 'click')))
  assert.ok(gentle.click.includes(previewLine('gentle', false, 'click')))
})
