import { onMounted, onUnmounted, shallowRef } from 'vue'
import { listen } from '@tauri-apps/api/event'
import { progressReport } from '../api/progress'
import { reminderAck } from '../api/ipc'
import { friendship } from '../assets/friendship'
import { createDeferredNotice, unlockMessage, visibleRewards, type Achievement } from '../assets/achievements'

export function usePetFriendship(
  say: (text: string) => void,
  celebrate: () => void,
  notice?: { busy: () => boolean; show: (text: string) => void },
) {
  let lines: string[] = []
  const rewards = shallowRef(new Set<string>())
  const subscriptions: Array<() => void> = []
  let disposed = false
  let generation = 0
  const deferred = createDeferredNotice(() => notice?.busy() ?? false, text => notice?.show(text))

  async function refresh(): Promise<Achievement[]> {
    const version = ++generation
    const report = await progressReport()
    const list = report.achievements ?? []
    if (version === generation && !disposed) {
      lines = friendship(report.points).lines
      rewards.value = visibleRewards(list)
    }
    return list
  }

  function register(promise: Promise<() => void>) {
    void promise.then(stop => {
      if (disposed) stop()
      else subscriptions.push(stop)
    }).catch(e => console.warn(e))
  }

  const reload = () => { void refresh().catch(e => console.warn('读取亲密度失败', e)) }

  onMounted(() => {
    register(listen<number>('progress://confirmed', ({ payload }) => {
      const bond = friendship(payload)
      celebrate()
      say(bond.current.points === payload ? bond.current.line : '休息记下啦，亲密度 +1！')
      reload()
    }))
    register(listen<string[]>('achievement://unlocked', async ({ payload }) => {
      try {
        deferred.push(unlockMessage(payload, await refresh()))
      } catch (e) {
        console.warn('读取成就失败', e)
      }
    }))
    register(listen('achievement://changed', reload))
    register(listen('progress://restored', () => {
      deferred.clear()
      reload()
    }))
    reload()
  })
  onUnmounted(() => {
    disposed = true
    deferred.clear()
    subscriptions.forEach(stop => stop())
  })

  async function confirm() {
    try {
      const { pendingId } = await progressReport()
      if (pendingId == null) {
        say('提醒后 30 分钟内可以记一次休息哦。')
        return
      }
      await reminderAck(pendingId)
    } catch (e) {
      say(String(e))
    }
  }

  return { confirm, rewards, withUnlocked: (base: string[]) => [...base, ...lines] }
}
