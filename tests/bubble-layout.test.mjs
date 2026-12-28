import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'

test('narrow bubbles keep three visible lines', () => {
  const source = readFileSync(new URL('../src/components/Bubble.vue', import.meta.url), 'utf8')
  assert.match(source, /-webkit-line-clamp:\s*3/)
  assert.match(source, /overflow-wrap:\s*anywhere/)
})
