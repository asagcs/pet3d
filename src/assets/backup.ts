export interface AutoSnapshot { file: string; day: string; at: string }

export interface BackupStatus {
  enabled: boolean
  lastSuccess: string | null
  count: number
  keep: number
  directory: string
  error: string | null
  notice: string | null
  retryInMinutes: number | null
  snapshots: AutoSnapshot[]
}

export interface BackupPreview {
  appVersion: string | null
  createdAt: string | null
  kind: string | null
  counts: { tasks: number; reminders: number; achievements: number; characters: number }
  missingCharacters: string[]
}

const kinds: Record<string, string> = {
  auto: '自动备份',
  manual: '手动备份',
  'before-restore': '恢复前快照',
  'before-upgrade': '升级快照',
}

export function formatTime(value: string | null | undefined) {
  if (!value) return '未知时间'
  const date = new Date(value)
  return Number.isNaN(date.getTime()) ? '未知时间' : date.toLocaleString('zh-CN', { hour12: false })
}

export function describePreview(preview: BackupPreview) {
  const kind = preview.kind ? kinds[preview.kind] ?? preview.kind : '旧版备份'
  const version = preview.appVersion ? `v${preview.appVersion}` : 'v0.6.0 或更早'
  const c = preview.counts
  return {
    source: `${kind} · ${version} · ${formatTime(preview.createdAt)}`,
    counts: `${c.tasks} 条待办记录 · ${c.reminders} 条休息记录 · ${c.achievements} 个成就 · ${c.characters} 个角色配置`,
    missing: preview.missingCharacters.length
      ? `缺少模型文件的角色：${preview.missingCharacters.join('、')}。恢复后需要重新关联。`
      : '',
  }
}

export function describeStatus(status: BackupStatus) {
  const last = status.lastSuccess ? `上次自动备份：${formatTime(status.lastSuccess)}` : '还没有自动备份'
  const kept = `已保留 ${status.count}/${status.keep} 份`
  const retry = status.error && status.retryInMinutes ? `，约 ${status.retryInMinutes} 分钟后自动重试` : ''
  return { summary: `${last} · ${kept}`, failure: status.error ? `自动备份失败：${status.error}${retry}` : '' }
}
