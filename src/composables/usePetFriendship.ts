import { onMounted, onUnmounted } from 'vue'
import { listen } from '@tauri-apps/api/event'
import { progressReport } from '../api/progress'
import { reminderAck } from '../api/ipc'
import { friendship } from '../assets/friendship'

export function usePetFriendship(say: (text: string) => void, celebrate: () => void) {
  let lines: string[] = []
  let unsubscribe: (() => void) | undefined
  let restored: (() => void) | undefined
  let disposed = false

  onMounted(async () => {
    const stop = await listen<number>('progress://confirmed', ({ payload }) => {
      const bond = friendship(payload)
      lines = bond.lines
      celebrate()
      say(bond.current.points === payload ? bond.current.line : '休息记下啦，亲密度 +1！')
    })
    if (disposed) return stop()
    unsubscribe = stop
    restored = await listen('progress://restored', async () => {
      lines = friendship((await progressReport()).points).lines
    })
    if (disposed) return restored()
    try {
      const report = await progressReport()
      lines = friendship(report.points).lines
    } catch (e) {
      console.warn('读取亲密度失败', e)
    }
  })
  onUnmounted(() => {
    disposed = true
    unsubscribe?.()
    restored?.()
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

  return { confirm, withUnlocked: (base: string[]) => [...base, ...lines] }
}
