import { onUnmounted, watch } from 'vue'
import { createReminderQueue, type AlertKind } from '../reminderQueue'
import type { LinePicker } from '../assets/dialogue'
import { usePetStore } from '../stores/pet'
import { useReminder } from './useReminder'

interface PetActions {
  line: LinePicker
  playMotion: (name: string) => void
  setVisualOffsetX: (offset: number) => void
  say: (message: string, ms?: number, kind?: AlertKind) => void
  chat: () => void
  soundEnabled: () => boolean
  apply?: (scene: string) => { action: string }
}

export function usePetRoutine({ line, playMotion, setVisualOffsetX, say, chat, soundEnabled, apply }: PetActions) {
  const pet = usePetStore()
  const alerts = createReminderQueue((alert, ms) => {
    const scene = alert.kind === 'notice' ? 'notice' : alert.kind === 'break' ? 'remind' : ''
    const decision = scene ? apply?.(scene) : undefined
    interact(decision?.action ?? (alert.kind === 'notice' ? 'stretch' : 'remind'))
    const message = alert.kind === 'task' ? alert.text : line(alert.kind === 'notice' ? 'notice' : 'remind')
    say(message, ms, alert.kind)
  }, pet.hideBubble)

  function taskDue(text: string) {
    alerts.enqueue({ kind: 'task', text })
  }
  let idleTimer: number | undefined
  let returnTimer: number | undefined

  function cancelIdle() {
    clearTimeout(idleTimer)
    clearTimeout(returnTimer)
    setVisualOffsetX(0)
  }

  function interact(motion: string) {
    cancelIdle()
    playMotion(motion)
    scheduleIdle()
  }

  function react(motion: string, line?: string) {
    if (alerts.active()) return
    interact(motion)
    if (line && !status.value?.fullscreen && !status.value?.quietUntil) say(line)
  }

  const { status } = useReminder({
    soundEnabled,
    onNotice: () => alerts.enqueue({ kind: 'notice' }),
    onFollowUp: () => alerts.enqueue({ kind: 'notice' }),
    onFired: () => alerts.enqueue({ kind: 'break' }),
    onMaskClosed(action) {
      alerts.clear()
      if (action === 'completed') {
        apply?.('completed')
        react('finish', line('completed'))
      }
      if (action === 'snoozed') react('idle_alt', line('snoozed'))
      if (action === 'skipped') react('idle')
    },
  })

  watch(() => status.value, (state, prev) => {
    if (state?.resting || state?.quietUntil || state?.fullscreen || state?.away) alerts.clear()
    if (state?.resting && !prev?.resting) apply?.('rest')
  })

  watch(() => status.value?.away, (away, wasAway) => {
    if (away) {
      cancelIdle()
      apply?.('away')
      playMotion('sleep')
    } else if (wasAway) {
      if (!status.value?.resting) apply?.('welcome')
      react('stretch', status.value?.quietUntil || !status.value?.enabled ? undefined : line('welcome'))
    }
  })

  function idleMotion(name: string, duration: number) {
    playMotion(name)
    returnTimer = window.setTimeout(() => {
      setVisualOffsetX(0)
      if (!pet.dragging) playMotion('idle')
      scheduleIdle()
    }, duration)
  }

  function scheduleIdle() {
    clearTimeout(idleTimer)
    idleTimer = window.setTimeout(() => {
      if (status.value?.away) return
      if (alerts.active() || status.value?.fullscreen || status.value?.resting || document.hidden || pet.dragging || pet.menuOpen || pet.bubbleVisible) return scheduleIdle()
      chat()
      if (pet.bubbleVisible) return scheduleIdle()
      const r = Math.random()
      if (r < 0.6) return idleMotion('idle_alt', 4000)
      if (r < 0.8) {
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

  onUnmounted(() => {
    alerts.clear()
    cancelIdle()
  })
  return { scheduleIdle, status, interact, taskDue, showingReminder: alerts.active }
}
