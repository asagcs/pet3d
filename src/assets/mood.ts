export type MoodName = '' | '害羞' | '气鼓鼓' | '开心' | '等你起身' | '打盹中' | '陪伴中'

export interface MoodInput {
  scene: string
  lastMood: MoodName | string
  now: number
  characterId: string
  personality: string
  availableActions: string[]
}

export interface MoodDecision {
  mood: MoodName
  ttlMs: number
  lineScene: string
  action: string
}

const TABLE: Record<string, { mood: MoodName; ttlMs: number; action: string }> = {
  head: { mood: '害羞', ttlMs: 45000, action: 'tap_head' },
  again: { mood: '害羞', ttlMs: 45000, action: 'tap_head' },
  whisper: { mood: '害羞', ttlMs: 45000, action: 'whisper' },
  more: { mood: '气鼓鼓', ttlMs: 20000, action: 'click_annoyed' },
  annoyed: { mood: '气鼓鼓', ttlMs: 20000, action: 'click_annoyed' },
  click: { mood: '开心', ttlMs: 45000, action: 'click_happy' },
  finish: { mood: '开心', ttlMs: 45000, action: 'finish' },
  completed: { mood: '开心', ttlMs: 45000, action: 'finish' },
  remind: { mood: '等你起身', ttlMs: 120000, action: 'remind' },
  notice: { mood: '等你起身', ttlMs: 120000, action: 'stretch' },
  welcome: { mood: '陪伴中', ttlMs: 20000, action: 'stretch' },
  away: { mood: '打盹中', ttlMs: 0, action: 'sleep' },
  rest: { mood: '陪伴中', ttlMs: 20000, action: 'idle' },
}

export function resolvePersonality(personality: string | undefined, flirty: boolean) {
  if (personality === 'gentle' || personality === 'proud' || personality === 'daily' || personality === 'flirty') {
    return personality
  }
  return flirty ? 'flirty' : 'daily'
}

export function decideMood(input: MoodInput): MoodDecision {
  const row = TABLE[input.scene] ?? { mood: (input.lastMood || '陪伴中') as MoodName, ttlMs: 45000, action: 'idle' }
  const action = input.availableActions.includes(row.action)
    ? row.action
    : input.availableActions.includes('idle')
      ? 'idle'
      : (input.availableActions[0] ?? 'idle')
  return { mood: row.mood, ttlMs: row.ttlMs, lineScene: input.scene, action }
}

export function previewSafe(scene: string, personality: string) {
  return decideMood({
    scene,
    lastMood: '',
    now: 0,
    characterId: 'preview',
    personality,
    availableActions: ['idle'],
  })
}
