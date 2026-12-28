import { onUnmounted, watch } from 'vue'
import type { LinePicker } from '../assets/dialogue'
import { usePetStore } from '../stores/pet'
import { useReminder } from './useReminder'

interface PetActions {
  line: LinePicker
  playMotion: (name: string, opts?: { loop?: boolean }) => void
  setVisualOffsetX: (offset: number) => void
  say: (message: string) => void
  soundEnabled: () => boolean
}

export function usePetRoutine({ line, playMotion, setVisualOffsetX, say, soundEnabled }: PetActions) {
  const pet = usePetStore()
  let idleTimer: number | undefined
  let returnTimer: number | undefined

  function cancelIdle() {
    clearTimeout(idleTimer)
    clearTimeout(returnTimer)
    setVisualOffsetX(0)
  }

  function react(motion: string, line?: string) {
    cancelIdle()
    playMotion(motion, { loop: false })
    if (line && !status.value?.fullscreen && !status.value?.quietUntil) say(line)
    scheduleIdle()
  }

  const { status } = useReminder({
    soundEnabled,
    onNotice: () => react('stretch', line('notice')),
    onFired: () => react('remind', line('remind')),
    onMaskClosed(action) {
      if (action === 'completed') react('finish', line('completed'))
      if (action === 'snoozed') react('idle_alt', line('snoozed'))
      if (action === 'skipped') react('idle')
    },
  })

  watch(() => status.value?.away, (away, wasAway) => {
    if (away) {
      cancelIdle()
      playMotion('sleep', { loop: true })
    } else if (wasAway) {
      react('stretch', status.value?.quietUntil || !status.value?.enabled ? undefined : line('welcome'))
    }
  })

  function idleMotion(name: string, duration: number) {
    playMotion(name, { loop: true })
    returnTimer = window.setTimeout(() => {
      setVisualOffsetX(0)
      if (!pet.dragging) playMotion('idle', { loop: true })
      scheduleIdle()
    }, duration)
  }

  function scheduleIdle() {
    clearTimeout(idleTimer)
    idleTimer = window.setTimeout(() => {
      if (status.value?.away) return
      if (status.value?.fullscreen || document.hidden || pet.dragging || pet.menuOpen) return scheduleIdle()
      const r = Math.random()
      if (r < 0.6) return idleMotion('idle_alt', 4000)
      if (r < 0.8) {
        if (!status.value?.quietUntil) say(line('longIdle'))
        return scheduleIdle()
      }
      if (r < 0.95) {
        const left = Math.random() < 0.5
        setVisualOffsetX(left ? -0.08 : 0.08)
        return idleMotion(left ? 'walk_left' : 'walk_right', 1600)
      }
      idleMotion('sleep', 30000 + Math.random() * 60000)
    }, 8000 + Math.random() * 12000)
  }

  onUnmounted(cancelIdle)
  return { scheduleIdle, status }
}
