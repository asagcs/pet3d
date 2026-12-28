import { onMounted, onUnmounted, ref } from 'vue'
import { listen } from '@tauri-apps/api/event'
import { progressReport, type Report } from '../api/progress'
import { reminderAck } from '../api/ipc'
import { friendship } from '../assets/friendship'

export function useProgress(notify: (text: string) => void) {
  const report = ref<Report>()
  const saving = ref(false)
  const subscriptions: Array<() => void> = []
  let timer: number | undefined
  let generation = 0

  async function refresh() {
    const version = ++generation
    try {
      const data = await progressReport()
      if (generation === version) report.value = data
    } catch (e) {
      notify(String(e))
    }
  }

  async function confirmBreak() {
    const id = report.value?.pendingId
    if (id == null || saving.value) return
    saving.value = true
    try {
      await reminderAck(id)
    } catch (e) {
      notify(String(e))
    } finally {
      saving.value = false
      await refresh()
    }
  }

  onMounted(() => {
    let closed = false
    function register(promise: Promise<() => void>) {
      void promise.then(stop => {
        if (closed) stop()
        else subscriptions.push(stop)
      }).catch(e => notify(String(e)))
    }
    subscriptions.push(() => { closed = true })
    for (const event of ['reminder://fired', 'mask://closed', 'task://changed', 'progress://restored', 'achievement://unlocked', 'achievement://changed']) {
      register(listen(event, refresh))
    }
    register(listen<number>('progress://confirmed', ({ payload }) => {
      const { current } = friendship(payload)
      notify(current.points === payload ? '解锁新称号 · ' + current.name : '休息已记录，亲密度 +1')
      void refresh()
    }))
    timer = window.setInterval(() => { if (!document.hidden) void refresh() }, 60000)
    window.addEventListener('focus', refresh)
    void refresh()
  })
  onUnmounted(() => {
    clearInterval(timer)
    window.removeEventListener('focus', refresh)
    subscriptions.forEach(stop => stop())
  })
  return { report, saving, confirmBreak }
}
