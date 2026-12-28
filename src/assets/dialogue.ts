import daily from './dialogues.json'
import flirty from './flirty.json'
import gentle from './gentle.json'
import proud from './proud.json'
import { resolvePersonality } from './mood'

export type Scene = keyof typeof daily
export type LinePicker = (scene: Scene) => string

const packs = { daily, flirty, gentle, proud } as const
const GENERIC = '我在这儿。'

export function linesFor(personality: string, scene: string): string[] {
  const pack = packs[personality as keyof typeof packs] ?? daily
  const own = (pack as Record<string, string[]>)[scene]
  if (own?.length) return own
  const neutral = (daily as Record<string, string[]>)[scene]
  if (neutral?.length) return neutral
  return [GENERIC]
}

// Keep a separate shuffled deck for each scene. Never repeat across a refill.
export function createDialogue(
  personality: () => string,
  withUnlocked: (lines: string[]) => string[],
  greeting: (style: string, scene: 'morning' | 'evening') => string | undefined = () => undefined,
): LinePicker {
  const decks = new Map<string, { key: string; left: string[]; last?: string }>()
  return scene => {
    const style = personality()
    const base = linesFor(style, scene)
    const extra = scene === 'morning' || scene === 'evening' ? greeting(style, scene) : undefined
    const lines = scene === 'click' ? withUnlocked(base) : extra ? [...base, extra] : base
    const key = style + '\n' + lines.join('\n')
    const deckKey = style + ':' + scene
    let deck = decks.get(deckKey)
    if (!deck || deck.key !== key || !deck.left.length) {
      const left = [...lines]
      for (let i = left.length - 1; i > 0; i--) {
        const j = Math.floor(Math.random() * (i + 1))
        ;[left[i], left[j]] = [left[j]!, left[i]!]
      }
      if (left.length > 1 && left[left.length - 1] === deck?.last) {
        left.unshift(left.pop()!)
      }
      deck = { key, left }
      decks.set(deckKey, deck)
    }
    deck.last = deck.left.pop() ?? GENERIC
    return deck.last
  }
}

export function previewLine(personality: string, flirty: boolean, scene: Scene) {
  return linesFor(resolvePersonality(personality, flirty), scene)[0] ?? GENERIC
}
