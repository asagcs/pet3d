import { listen } from '@tauri-apps/api/event'
import { onMounted, onUnmounted, ref } from 'vue'
import type { ReminderFiredPayload, ReminderStatus } from '../api/types'
import * as ipc from '../api/ipc'

function playBeep() {
  try {
    const ctx = new AudioContext()
    const osc = ctx.createOscillator()
    const gain = ctx.createGain()
    osc.type = 'sine'
    osc.frequency.value = 660
    gain.gain.value = 0.18
    osc.connect(gain)
    gain.connect(ctx.destination)
    osc.start()
    gain.gain.exponentialRampToValueAtTime(0.001, ctx.currentTime + 0.5)
    osc.stop(ctx.currentTime + 0.55)
    setTimeout(() => ctx.close(), 800)
  } catch {
    // ignore
  }
}

export function useReminder(handlers: {
  onNotice?: () => void
  onFollowUp?: () => void
  onFired?: (p: ReminderFiredPayload) => void
  onState?: (s: ReminderStatus) => void
  onMaskClosed?: (action: string) => void
  soundEnabled?: () => boolean
}) {
  const status = ref<ReminderStatus | null>(null)
  const unsubs: Array<() => void> = []

  onMounted(async () => {
    try {
      status.value = await ipc.reminderStatus()
    } catch {
      // 非 tauri 环境
    }
    unsubs.push(await listen('reminder://notice', () => handlers.onNotice?.()))
    unsubs.push(await listen('reminder://followup', () => handlers.onFollowUp?.() ?? handlers.onNotice?.()))
    unsubs.push(
      await listen<ReminderFiredPayload>('reminder://fired', (e) => {
        if (handlers.soundEnabled?.()) playBeep()
        handlers.onFired?.(e.payload)
      }),
    )
    unsubs.push(
      await listen<ReminderStatus>('reminder://state', (e) => {
        status.value = e.payload
        handlers.onState?.(e.payload)
      }),
    )
    unsubs.push(
      await listen<{ action: string }>('mask://closed', (e) => {
        handlers.onMaskClosed?.(e.payload.action)
      }),
    )
  })

  onUnmounted(() => {
    unsubs.forEach((u) => u())
  })

  return { status, playBeep }
}
