import type { ReminderStatus } from './api/types'

function time(timestamp: number) {
  return new Date(timestamp * 1000).toLocaleTimeString('zh-CN', {
    hour: '2-digit', minute: '2-digit', hourCycle: 'h23',
  })
}

export function reminderDisplay(s?: ReminderStatus, now = Date.now()) {
  if (!s) return { tone: 'loading', title: '读取中', detail: '正在获取提醒状态…' }
  if (!s.enabled) return { tone: 'off', title: '已关闭', detail: '久坐提醒不会响，定时待办仍有效' }

  let pause = ''
  if (s.quietUntil) {
    const tomorrow = new Date(s.quietUntil * 1000).toDateString() !== new Date(now).toDateString()
    pause = `免打扰至${tomorrow ? '明天 ' : ''}${time(s.quietUntil)}`
  } else if (s.fullscreen) pause = '全屏暂停，退出全屏后继续'
  else if (s.away) pause = '离席暂停，回来后重新计时'
  else if (!s.running || !s.nextAt) pause = '计时已暂停'

  if (pause) return { tone: 'paused', title: '已开启 · 暂停中', detail: pause }
  const seconds = Math.max(0, s.nextAt! - Math.floor(now / 1000))
  const countdown = Math.floor(seconds / 60) + ':' + String(seconds % 60).padStart(2, '0')
  return {
    tone: 'on', title: '已开启',
    detail: `下次 ${time(s.nextAt!)} · 剩余 ${countdown}`,
  }
}
