// Indices refer to the TapBody group in the bundled Live2D model.
interface Cue {
  motion: number
  face: string
  duration: number
  soften?: [number, string]
}

export const reactions = {
  tap_head: { motion: 0, face: 'exp_06', duration: 3400, soften: [1900, 'exp_02'] },
  click_happy: { motion: 2, face: 'exp_02', duration: 3800 },
  click_annoyed: { motion: 4, face: 'exp_08', duration: 4900, soften: [3000, 'exp_05'] },
  whisper: { motion: 0, face: 'exp_06', duration: 4400 },
  remind: { motion: 1, face: 'exp_07', duration: 4300, soften: [1500, 'exp_04'] },
  finish: { motion: 3, face: 'exp_04', duration: 6500, soften: [4200, 'exp_02'] },
  stretch: { motion: 5, face: 'exp_02', duration: 4500 },
} satisfies Record<string, Cue>

export type Reaction = keyof typeof reactions

export function clickReaction(head: boolean, response: 'again' | 'more' | null) {
  if (response === 'more') return 'click_annoyed'
  return head || response === 'again' ? 'tap_head' : 'click_happy'
}

// A new motion owns the face until it finishes or is interrupted.
export class FaceSequence {
  private timers: number[] = []
  constructor(private show: (face: string) => void) {}

  cancel() {
    for (const timer of this.timers) window.clearTimeout(timer)
    this.timers = []
  }

  start(face: string, duration?: number, soften?: [number, string]) {
    this.cancel()
    if (!face) return
    this.show(face)
    if (soften) this.timers.push(window.setTimeout(() => this.show(soften[1]), soften[0]))
    if (duration) this.timers.push(window.setTimeout(() => this.show('exp_01'), duration))
  }

  react(name: Reaction) {
    const cue: Cue = reactions[name]
    this.start(cue.face, cue.duration, cue.soften)
    return cue.motion
  }
}
