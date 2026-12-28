export interface Achievement {
  id: string
  reward: string
  current: number
  target: number
  unlockedAt: string | null
  enabled: boolean
}

interface Copy {
  title: string
  description: string
  reward: string
}

export const achievementCopy: Record<string, Copy> = {
  first_break: { title: '起身第一步', description: '首次确认休息', reward: '纪念徽章' },
  five_breaks: { title: '五次小憩', description: '累计确认 5 次休息', reward: '额外问候台词' },
  three_days: { title: '三日同行', description: '在 3 个不同日期确认休息', reward: '成长页称号「规律同行」' },
  thirty_breaks: { title: '三十次呼吸', description: '累计确认 30 次休息', reward: '暖色气泡' },
}

export const rewardGreetings: Record<string, { morning: string; evening: string }> = {
  flirty: { morning: '早安，今天也记得起来走走。', evening: '晚上了，今天的散步我都记着。' },
  daily: { morning: '早上好，今天也记得活动一下。', evening: '晚上好，今天活动得怎么样？' },
  gentle: { morning: '早安，今天也照顾好自己。', evening: '晚上好，今天也辛苦啦。' },
  proud: { morning: '早，今天可别忘了起来动动。', evening: '哼，今天有好好休息吗？' },
}

export function copyOf(id: string): Copy {
  return achievementCopy[id] ?? { title: id, description: '', reward: '' }
}

export function activeRewards(list: Achievement[] = []) {
  return new Set(list.filter(a => a.unlockedAt && a.enabled).map(a => a.reward))
}

/** Rewards that need a capability stay owned while the current character cannot show them. */
export function visibleRewards(list: Achievement[] = [], capabilities: string[] = ['badge', 'greeting', 'title', 'bubble_color']) {
  return new Set([...activeRewards(list)].filter(reward => capabilities.includes(reward)))
}

export function unlockMessage(ids: string[], list: Achievement[] = []) {
  const titles = [...new Set(ids)]
    .filter(id => list.some(a => a.id === id && a.unlockedAt))
    .map(id => copyOf(id).title)
  if (!titles.length) return ''
  if (titles.length === 1) return `解锁成就「${titles[0]}」`
  return `解锁 ${titles.length} 项成就：${titles.join('、')}`
}

export function createDeferredNotice(busy: () => boolean, show: (text: string) => void) {
  let pending: string[] = []
  let timer: number | undefined

  function flush() {
    timer = undefined
    if (!pending.length) return
    if (busy()) {
      timer = window.setTimeout(flush, 1000)
      return
    }
    const text = pending.join('；')
    pending = []
    show(text)
  }

  return {
    push(text: string) {
      if (!text) return
      pending.push(text)
      if (timer === undefined) timer = window.setTimeout(flush, 600)
    },
    clear() {
      pending = []
      clearTimeout(timer)
      timer = undefined
    },
  }
}
