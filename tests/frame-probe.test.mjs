import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import ts from 'typescript'

const source = readFileSync(new URL('../src/FrameProbe.ts', import.meta.url), 'utf8')
const js = ts.transpile(source, { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext })
const { FrameProbe } = await import('data:text/javascript,' + encodeURIComponent(js))

test('a fully transparent frame is not a healthy frame, samples only on request', () => {
  let acks = 0
  let draws = 0
  const data = new Uint8ClampedArray(24 * 24 * 4)
  const context = { clearRect() {}, drawImage() { draws++ }, getImageData: () => ({ data }) }
  globalThis.document = { createElement: () => ({ getContext: () => context }) }
  const probe = new FrameProbe(() => acks++)
  const canvas = { width: 315, height: 390 }
  probe.request()
  probe.rendered(canvas)
  assert.equal(acks, 0)
  data.fill(255)
  probe.rendered(canvas)
  assert.equal(draws, 1)
  probe.request()
  probe.rendered(canvas)
  assert.equal(acks, 1)
})
