import type { ReminderStatus } from './api/types'

function time(timestamp: number) {
  return new Date(timestamp * 1000).toLocaleTimeString('zh-CN', {
    hour: '2-digit', minute: '2-digit', hourCycle: 'h23',
  })
}

export function reminderDisplay(s?: ReminderStatus, now = Date.now()) {
  if (!s) return { tone: 'loading', title: '读取中', detail: '正在获取提醒状态…' }
  if (s.resting) return {
    tone: 'paused', title: s.enabled ? '已开启' : '已关闭',
    detail: s.enabled ? '休息中 · 结束后重新计时' : '休息中 · 定时提醒保持关闭',
  }
  if (!s.enabled) return { tone: 'off', title: '已关闭', detail: '久坐提醒不会响，定时待办仍有效' }

  const reason = s.pauseReason
  if (reason === 'quiet' || s.quietUntil) {
    const until = s.quietUntil ?? s.nextBoundary
    const tomorrow = until != null && new Date(until * 1000).toDateString() !== new Date(now).toDateString()
    return {
      tone: 'paused', title: '已开启 · 暂停中',
      detail: until ? `免打扰至${tomorrow ? '明天 ' : ''}${time(until)}` : '免打扰中',
    }
  }
  if (reason === 'lunch') {
    return {
      tone: 'paused',
      title: s.nextBoundary ? `已开启 · 午休至 ${time(s.nextBoundary)}` : '已开启 · 午休',
      detail: '午休结束后从完整间隔重新计时',
    }
  }
  if (reason === 'offHours') {
    return {
      tone: 'paused', title: '已开启 · 暂停中',
      detail: s.nextBoundary ? `非工作时段 · 下次上班 ${time(s.nextBoundary)}` : '非工作时段',
    }
  }
  if (reason === 'fullscreen' || s.fullscreen) {
    return { tone: 'paused', title: '已开启 · 暂停中', detail: '全屏暂停，退出全屏后继续' }
  }
  if (reason === 'away' || s.away) {
    return { tone: 'paused', title: '已开启 · 暂停中', detail: '离席暂停，回来后重新计时' }
  }
  if (!s.running || !s.nextAt) {
    return { tone: 'paused', title: '已开启 · 暂停中', detail: '计时已暂停' }
  }
  const seconds = Math.max(0, s.nextAt - Math.floor(now / 1000))
  const countdown = Math.floor(seconds / 60) + ':' + String(seconds % 60).padStart(2, '0')
  return {
    tone: 'on', title: '已开启',
    detail: `下次 ${time(s.nextAt)} · 剩余 ${countdown}`,
  }
}
