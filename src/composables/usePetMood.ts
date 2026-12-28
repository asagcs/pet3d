import { onUnmounted, ref } from 'vue'
import type { LinePicker, Scene } from '../assets/dialogue'
import { decideMood, type MoodName } from '../assets/mood'

const ACTIONS = ['tap_head', 'click_happy', 'click_annoyed', 'whisper', 'remind', 'finish', 'stretch', 'sleep', 'idle']

export function usePetMood(
  style: () => string | undefined,
  pick: LinePicker,
  character: () => { id: string; actions: string[] } = () => ({ id: 'mao', actions: ACTIONS }),
) {
  const mood = ref<MoodName | ''>('')
  let timer: number | undefined
  let generation = 0

  function feel(value: string, ttlMs = 45000) {
    const token = ++generation
    mood.value = value as MoodName
    clearTimeout(timer)
    if (!ttlMs) return
    timer = window.setTimeout(() => {
      if (token === generation) mood.value = ''
    }, ttlMs)
  }

  function apply(scene: string) {
    const decision = decideMood({
      scene,
      lastMood: mood.value,
      now: Date.now(),
      characterId: character().id,
      personality: style() ?? '',
      availableActions: character().actions,
    })
    if (decision.mood) feel(decision.mood, decision.ttlMs)
    return decision
  }

  onUnmounted(() => {
    generation++
    clearTimeout(timer)
  })

  const line: LinePicker = scene => pick(scene)
  const preview = (scene: Scene) => pick(scene)
  return { mood, line, feel, apply, preview }
}
