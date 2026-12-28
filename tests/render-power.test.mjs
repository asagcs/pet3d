import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import ts from 'typescript'

const source = readFileSync(new URL('../src/RenderPower.ts', import.meta.url), 'utf8')
const js = ts.transpile(source, { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext })
const { RenderPower } = await import('data:text/javascript,' + encodeURIComponent(js))

test('idle, input, battery, visibility and disposal', async t => {
  t.mock.timers.enable({ apis: ['setTimeout'] })
  globalThis.window = new EventTarget()
  window.setTimeout = setTimeout
  globalThis.document = new EventTarget()
  const battery = new EventTarget()
  battery.charging = true
  Object.defineProperty(globalThis, 'navigator', { configurable: true, value: { getBattery: async () => battery } })
  let fps
  const power = new RenderPower(value => { fps = value })
  power.setLimit(60)
  await Promise.resolve()
  assert.equal(fps, 60)
  t.mock.timers.tick(30000)
  assert.equal(fps, 15)
  window.dispatchEvent(new Event('pointermove'))
  assert.equal(fps, 60)
  battery.charging = false
  battery.dispatchEvent(new Event('chargingchange'))
  assert.equal(fps, 30)
  document.hidden = true
  document.dispatchEvent(new Event('visibilitychange'))
  assert.equal(fps, 30)
  power.setVisible(false)
  assert.equal(fps, 0)
  t.mock.timers.tick(30000)
  assert.equal(fps, 0)
  power.setVisible(true)
  document.hidden = false
  document.dispatchEvent(new Event('visibilitychange'))
  assert.equal(fps, 15)
  power.dispose()
  window.dispatchEvent(new Event('focus'))
  assert.equal(fps, 15)
})
