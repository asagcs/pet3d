import type { CharacterView, MotionRef } from '../api/types'

export const BUILTIN_MODEL = '/live2d/models/Mao/Mao.model3.json'

export const BUILTIN_CHARACTER: CharacterView = {
  id: 'builtin-mao',
  name: 'Mao',
  builtin: true,
  active: true,
  needsRelink: false,
  modelUrl: BUILTIN_MODEL,
  scale: 1,
  opacity: 1,
  personality: '',
  flirtyDialogue: true,
  motions: {
    idle: { group: 'Idle', index: 0 },
    idle_alt: { group: 'Idle', index: 1 },
    tap_head: { group: 'TapBody', index: 0 },
    click_happy: { group: 'TapBody', index: 2 },
    click_annoyed: { group: 'TapBody', index: 4 },
    whisper: { group: 'TapBody', index: 0 },
    remind: { group: 'TapBody', index: 1 },
    finish: { group: 'TapBody', index: 3 },
    stretch: { group: 'TapBody', index: 5 },
    drag: { group: 'TapBody', index: 1 },
    walk_left: { group: 'TapBody', index: 2 },
    walk_right: { group: 'TapBody', index: 2 },
    sleep: { group: 'Idle', index: 0 },
  },
  faces: {
    idle: 'exp_01',
    idle_alt: 'exp_02',
    tap_head: 'exp_06',
    click_happy: 'exp_02',
    click_annoyed: 'exp_08',
    whisper: 'exp_06',
    remind: 'exp_07',
    finish: 'exp_04',
    stretch: 'exp_02',
    sleep: 'exp_03',
    drag: 'exp_07',
  },
  missingOptional: [],
}

export function resolveMotion(character: CharacterView, action: string): MotionRef {
  return character.motions[action] ?? character.motions.idle ?? { group: 'Idle', index: 0 }
}

export function resolveFace(character: CharacterView, action: string) {
  return character.faces[action] ?? character.faces.idle ?? ''
}

export function availableActions(character: CharacterView) {
  const names = Object.keys(character.motions)
  return names.length ? names : ['idle']
}

export function createSwitchGate() {
  let generation = 0
  let committed = BUILTIN_CHARACTER.id
  return {
    begin() {
      generation += 1
      return generation
    },
    accept(token: number) {
      return token === generation
    },
    commit(id: string, token: number) {
      if (token !== generation) return false
      committed = id
      return true
    },
    current: () => committed,
    cancel() {
      generation += 1
    },
  }
}
