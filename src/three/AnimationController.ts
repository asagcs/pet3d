import * as THREE from 'three'

export type AnimState =
  | 'idle'
  | 'walking'
  | 'dragging'
  | 'interacting'
  | 'reminding'
  | 'sleeping'

const PRIORITY: Record<string, number> = {
  remind: 100,
  drag: 80,
  click_happy: 60,
  click_annoyed: 60,
  stretch: 60,
  walk_left: 40,
  walk_right: 40,
  sleep: 30,
  idle_alt: 25,
  idle: 20,
}

const STATE_OF: Record<string, AnimState> = {
  idle: 'idle',
  idle_alt: 'idle',
  walk_left: 'walking',
  walk_right: 'walking',
  sleep: 'sleeping',
  click_happy: 'interacting',
  click_annoyed: 'interacting',
  drag: 'dragging',
  remind: 'reminding',
  stretch: 'interacting',
}

export class AnimationController {
  private mixer: THREE.AnimationMixer
  private actions = new Map<string, THREE.AnimationAction>()
  private current: string | null = null
  private currentPriority = 0
  state: AnimState = 'idle'
  private clickTimes: number[] = []

  constructor(root: THREE.Object3D, clips: THREE.AnimationClip[]) {
    this.mixer = new THREE.AnimationMixer(root)
    const names = new Set(clips.map((c) => c.name))
    const required = [
      'idle',
      'idle_alt',
      'walk_left',
      'walk_right',
      'sleep',
      'click_happy',
      'click_annoyed',
      'drag',
      'remind',
      'stretch',
    ]
    for (const name of required) {
      if (!names.has(name)) {
        console.warn(`[动画] 缺少 clip: ${name}，将降级到 idle`)
      }
    }
    for (const clip of clips) {
      const action = this.mixer.clipAction(clip)
      this.actions.set(clip.name, action)
    }
    this.mixer.addEventListener('finished', ({ action }) => {
      if (this.current && action === this.actions.get(this.current)) {
        this.currentPriority = 0
        this.play('idle', { loop: true, priority: 20 })
      }
    })
  }

  play(
    name: string,
    opts: { loop?: boolean; fadeMs?: number; priority?: number } = {},
  ) {
    const clipName = this.actions.has(name) ? name : 'idle'
    if (!this.actions.has(clipName)) return
    const priority = opts.priority ?? PRIORITY[clipName] ?? 20
    if (clipName !== 'idle' && this.current && priority < this.currentPriority && this.current !== clipName) {
      return
    }
    const next = this.actions.get(clipName)!
    const fade = (opts.fadeMs ?? 200) / 1000
    const loop = opts.loop ?? ['idle', 'idle_alt', 'walk_left', 'walk_right', 'sleep', 'drag'].includes(clipName)
    next.reset()
    next.setLoop(loop ? THREE.LoopRepeat : THREE.LoopOnce, loop ? Infinity : 1)
    next.clampWhenFinished = !loop
    if (this.current && this.actions.has(this.current)) {
      const prev = this.actions.get(this.current)!
      next.crossFadeFrom(prev, fade, false)
    } else {
      next.fadeIn(fade)
    }
    next.play()
    this.current = clipName
    this.currentPriority = priority
    this.state = STATE_OF[clipName] ?? 'idle'
  }

  onClick(): 'click_happy' | 'click_annoyed' {
    const now = Date.now()
    this.clickTimes = this.clickTimes.filter((t) => now - t < 3000)
    this.clickTimes.push(now)
    if (this.clickTimes.length >= 5) {
      this.clickTimes = []
      this.play('click_annoyed', { loop: false, priority: 60 })
      return 'click_annoyed'
    }
    this.play('click_happy', { loop: false, priority: 60 })
    return 'click_happy'
  }

  update(dt: number) {
    this.mixer.update(dt)
  }

  dispose() {
    this.mixer.stopAllAction()
    this.actions.clear()
  }
}
