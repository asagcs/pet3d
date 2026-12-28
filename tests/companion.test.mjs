import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import ts from 'typescript'

const source = readFileSync(new URL('../src/assets/companion.ts', import.meta.url), 'utf8')
const js = ts.transpile(source, { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext })
const { createChatClock, createTaps, voice } = await import('data:text/javascript,' + encodeURIComponent(js))
const at = (hour, minute = 0, day = 1) => new Date(2026, 5, day, hour, minute)

test('daily greetings and cooldown survive a restart', () => {
  const data = new Map()
  const storage = { getItem: k => data.get(k), setItem: (k,v) => data.set(k,v) }
  const say = time => createChatClock()(time, {}, storage)
  assert.equal(say(at(6)), 'morning')
  assert.equal(say(at(6,19)), undefined)
  assert.equal(say(at(6,20)), 'longIdle')
  assert.equal(say(at(12)), 'noon')
  assert.equal(say(at(15)), 'afternoon')
  assert.equal(say(at(18)), 'evening')
  assert.equal(say(at(19)), 'longIdle')
  assert.equal(say(at(6,0,2)), 'morning')
})

test('quiet periods do not consume a greeting', () => {
  const chat = createChatClock()
  for (const key of ['away', 'fullscreen', 'quietUntil', 'resting']) {
    assert.equal(chat(at(9), { [key]: true }), undefined)
  }
  assert.equal(chat(at(5), {}), undefined)
  assert.equal(chat(at(23), {}), undefined)
  assert.equal(chat(at(9), { nextAt: at(9,2).getTime()/1000 }), undefined)
  assert.equal(chat(at(9), {}), 'morning')
})

test('slow taps have two milestones, double clicks and pauses reset them', () => {
  const tap = createTaps()
  assert.deepEqual([0,1,2,3,4].map(n => tap(n*1000)), [null,null,'again',null,'more'])
  assert.equal(tap(9000), null)
  assert.equal(tap(10000), null)
  assert.equal(tap(10100, 2), null)
  assert.equal(tap(11100), null)
  assert.equal(tap(12100), null)
  assert.equal(tap(13100), 'again')
})

test('legacy styles and both additional personalities have distinct voices', () => {
  const voices = [voice('',true),voice('',false),voice('gentle',false),voice('proud',false)]
  for (const key of ['morning','evening','again','more']) {
    assert.equal(new Set(voices.map(v => v[key])).size,4)
  }
})

test('custom window spans midnight, excluding its end and respecting cooldown', () => {
  const clock = createChatClock()
  const prefs = { start: 22, end: 3, interval: 60, greetingsOnly: false }
  const chat = time => clock(time, {}, undefined, prefs)
  assert.equal(chat(at(21,59)), undefined)
  assert.equal(chat(at(22)), 'evening')
  assert.equal(chat(at(22,59)), undefined)
  assert.equal(chat(at(23)), 'lateNight')
  assert.equal(chat(at(0,0,2)), 'lateNight')
  assert.equal(chat(at(3,0,2)), undefined)
  prefs.end = 22
  assert.equal(chat(at(3,0,2)), 'lateNight')
})

test('greetings only obeys selected hours and never fills gaps with chatter', () => {
  const clock = createChatClock()
  const prefs = { start: 8, end: 19, interval: 20, greetingsOnly: true }
  const chat = hour => clock(at(hour), {}, undefined, prefs)
  assert.equal(chat(7), undefined)
  assert.equal(chat(8), 'morning')
  assert.equal(chat(10), undefined)
  assert.equal(chat(13), undefined)
  assert.equal(chat(18), 'evening')
  assert.equal(chat(19), undefined)
  prefs.greetingsOnly = false
  prefs.end = 21
  assert.equal(chat(19), 'longIdle')
})

test('blocked greetings keep their slot and cooldown survives style reloads', () => {
  const data = new Map()
  const storage = { getItem: k => data.get(k), setItem: (k, v) => data.set(k, v) }
  const first = createChatClock()
  assert.equal(first(at(9), { quietUntil: 1 }, storage), undefined)
  assert.equal(data.get('chat.morning'), undefined)
  assert.equal(first(at(9), {}, storage), 'morning')
  const reloaded = createChatClock()
  assert.equal(reloaded(at(9, 5), {}, storage), undefined)
  assert.equal(reloaded(at(9, 20), {}, storage), 'longIdle')
})

test('clock rollback does not dump a burst of chatter', () => {
  const clock = createChatClock()
  assert.equal(clock(at(10), {}, undefined, { start: 6, end: 23, interval: 20, greetingsOnly: false }), 'morning')
  assert.equal(clock(at(9), {}, undefined, { start: 6, end: 23, interval: 20, greetingsOnly: false }), undefined)
})
