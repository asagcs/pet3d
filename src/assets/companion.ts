import type { ChatSettings, ReminderStatus } from '../api/types'

const voices = {
  flirty: {
    morning: '早安。第一眼就看到你，赚了。',
    evening: '晚风有点凉，借我一只手？',
    again: '又碰我？这回可不算手滑了。',
    more: '好啦，再撩我就要反客为主了。',
  },
  gentle: {
    morning: '早呀，今天也按自己的节奏来。',
    evening: '辛苦啦，今晚留点时间给自己。',
    again: '嗯，我在听呢。', more: '把今天的好心情都分给你。',
  },
  proud: {
    morning: '早！我才没特意等你起床。',
    evening: '都晚上了，还想让我陪你加班？',
    again: '戳这么多下，想夸我就直说。',
    more: '哼，今天的摸头名额用完啦。',
  },
  daily: {
    morning: '早上好！今天先做哪一件？',
    evening: '晚上好，今天有什么开心事？',
    again: '收到收到，找我什么事？', more: '再点下去，我要学会打鼓了。',
  },
}
export function voice(style: string, flirty: boolean) {
  if (style === 'gentle' || style === 'proud') return voices[style]
  return flirty ? voices.flirty : voices.daily
}

export function createTaps() {
  let last = -Infinity
  let count = 0
  return (now: number, detail = 1) => {
    if (detail > 1) {
      count = 0
      last = -Infinity
      return null
    }
    count = now - last > 3500 ? 1 : count + 1
    last = now
    return count === 3 ? 'again' : count === 5 ? 'more' : null
  }
}

export function chatStorage() {
  try { return window.localStorage } catch { return undefined }
}

const defaults: ChatSettings = { start: 6, end: 23, interval: 20, greetingsOnly: false }

function inWindow(hour: number, { start, end }: ChatSettings) {
  if (start === end) return true
  return start < end ? hour >= start && hour < end : hour >= start || hour < end
}

export type ChatScene = 'morning' | 'evening' | 'noon' | 'afternoon' | 'lateNight' | 'longIdle'

export function createChatClock() {
  let last = 0
  const greeted = new Set<string>()
  return (now: Date, status: ReminderStatus | null, storage?: Pick<Storage, 'getItem' | 'setItem'>, prefs = defaults): ChatScene | undefined => {
    if (!status || status.away || status.fullscreen || status.quietUntil || status.resting) return
    const time = now.getTime()
    if (status.nextAt && status.nextAt * 1000 - time < 130000) return
    const hour = now.getHours()
    if (!inWindow(hour, prefs)) return
    const period = hour >= 6 && hour < 11 ? 'morning' : hour >= 18 && hour < 23 ? 'evening' : null
    if (prefs.greetingsOnly && !period) return
    const date = now.toDateString()
    try {
      last = Math.max(last, Number(storage?.getItem('chat.last')) || 0)
      if (period && storage?.getItem('chat.' + period) === date) greeted.add(date + period)
    } catch { /* Keep session timing if browser storage is unavailable. */ }
    if (time < last) last = time
    if (time - last < prefs.interval * 60000) return
    const greeting = period && !greeted.has(date + period) ? period : null
    if (prefs.greetingsOnly && !greeting) return
    if (greeting) greeted.add(date + greeting)
    last = time
    try {
      storage?.setItem('chat.last', String(time))
      if (greeting) storage?.setItem('chat.' + greeting, date)
    } catch { /* Session state is still valid. */ }
    return greeting ?? chatterScene(hour)
  }
}

function chatterScene(hour: number): ChatScene {
  if (hour >= 11 && hour < 13) return 'noon'
  if (hour >= 13 && hour < 18) return 'afternoon'
  if (hour >= 23 || hour < 6) return 'lateNight'
  return 'longIdle'
}
