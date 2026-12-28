import daily from './dialogues.json'
import flirty from './flirty.json'

export type Scene = keyof typeof daily
export type LinePicker = (scene: Scene) => string

// Keep a separate shuffled deck for each scene. Never repeat across a refill.
export function createDialogue(isFlirty: () => boolean, withUnlocked: (lines: string[]) => string[]): LinePicker {
  const decks = new Map<Scene, { key: string; left: string[]; last?: string }>()
  return scene => {
    const base = (isFlirty() ? flirty : daily)[scene]
    const lines = scene === 'click' ? withUnlocked(base) : base
    const key = lines.join('\n')
    let deck = decks.get(scene)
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
      decks.set(scene, deck)
    }
    deck.last = deck.left.pop() ?? ''
    return deck.last
  }
}
