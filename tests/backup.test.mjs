import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import ts from 'typescript'

const source = readFileSync(new URL('../src/assets/backup.ts', import.meta.url), 'utf8')
const js = ts.transpile(source, { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext })
const { describePreview, describeStatus, formatTime } = await import('data:text/javascript,' + encodeURIComponent(js))

const counts = { tasks: 3, reminders: 2, achievements: 1, characters: 2 }

test('restore preview names version, counts and missing characters', () => {
  const legacy = describePreview({ appVersion: null, createdAt: null, kind: null, counts, missingCharacters: [] })
  assert.match(legacy.source, /旧版备份/)
  assert.match(legacy.source, /未知时间/)
  assert.match(legacy.counts, /3 条待办/)
  assert.equal(legacy.missing, '')
  const auto = describePreview({ appVersion: '1.0.0', createdAt: '2026-12-28T08:00:00Z', kind: 'auto', counts, missingCharacters: ['旅人'] })
  assert.match(auto.source, /自动备份 · v1\.0\.0/)
  assert.match(auto.missing, /旅人/)
  assert.equal(formatTime('broken'), '未知时间')
})

test('backup status shows failures with the retry delay', () => {
  const base = { enabled: true, lastSuccess: null, count: 0, keep: 7, directory: 'x', error: null, notice: null, retryInMinutes: null, snapshots: [] }
  assert.match(describeStatus(base).summary, /还没有自动备份 · 已保留 0\/7 份/)
  assert.equal(describeStatus(base).failure, '')
  const failed = describeStatus({ ...base, error: '磁盘空间不足', retryInMinutes: 15 })
  assert.match(failed.failure, /磁盘空间不足，约 15 分钟后自动重试/)
})
