import { hasVisiblePixels, type FrameProbe } from '../FrameProbe'
import { RenderPower } from '../RenderPower'
import { Application, Assets, type Renderer, type WebGLRenderer } from 'pixi.js'
import { Live2DModel, MotionPriority } from '@jannchie/pixi-live2d-display/cubism4'

import type { CharacterView } from '../api/types'
import { BUILTIN_CHARACTER, resolveFace, resolveMotion } from './character'
import { FaceSequence, reactions, type Reaction } from './reactions'

export class Live2DRenderer {
  private app: Application | null = null
  private model: Live2DModel | null = null
  private canvas: HTMLCanvasElement
  private power: RenderPower
  private disposed = false
  private faces = new FaceSequence(face => { void this.model?.expression(face).catch(() => {}) })
  private offsetX = 0
  private origW = 1000
  private origH = 1000
  private sleeping = false
  private character: CharacterView = BUILTIN_CHARACTER
  private modelUrl = ''
  private queue: Promise<unknown> = Promise.resolve()

  constructor(canvas: HTMLCanvasElement, private probe: FrameProbe) {
    this.canvas = canvas
    this.power = new RenderPower(fps => {
      if (!this.app) return
      if (!fps) return this.app.ticker.stop()
      this.app.ticker.minFPS = 0
      this.app.ticker.maxFPS = fps
      this.app.ticker.start()
    })
  }

  private getPhysicalSize() {
    const dpr = Math.min(window.devicePixelRatio || 1, 2)
    const cw = this.canvas.clientWidth || 210
    const ch = this.canvas.clientHeight || 260
    return {
      pw: Math.max(1, Math.round(cw * dpr)),
      ph: Math.max(1, Math.round(ch * dpr)),
      dpr,
    }
  }

  async load(modelUrl = BUILTIN_CHARACTER.modelUrl, character: CharacterView = BUILTIN_CHARACTER) {
    this.character = character
    const { pw, ph } = this.getPhysicalSize()

    const app = new Application()
    // 直接使用物理像素尺寸 + resolution=1，避免高 DPI 下 Live2D 插件 screen 与 viewport 不一致导致的偏左/缩半；
    // CSS 通过 width:100%; height:100% 展示，仍保持 2x 高清渲染。
    await app.init({
      canvas: this.canvas,
      preference: 'webgl',
      width: pw,
      height: ph,
      resolution: 1,
      autoDensity: false,
      backgroundAlpha: 0,
      clearBeforeRender: true,
      premultipliedAlpha: true,
      antialias: true,
      powerPreference: 'low-power',
      // Live2D binds raw GL textures, so Pixi's collector would free textures still in use.
      // Models release their own textures in release().
      gcActive: false,
    })
    if (this.disposed) {
      app.destroy(false)
      return
    }
    this.app = app
    this.power.refresh()

    const model = await this.createModel(modelUrl)
    if (this.disposed) {
      await this.release(model)
      return
    }
    app.renderer.runners.postrender.add({ postrender: () => this.probe.rendered(this.canvas) })
    this.attach(model, modelUrl, character)
    this.play('idle')
  }

  private async createModel(modelUrl: string) {
    const app = this.app!
    const loading = Live2DModel.from(modelUrl, {
      ticker: app.ticker,
      autoFocus: false,
      autoHitTest: false,
    })
    let timer: ReturnType<typeof setTimeout> | undefined
    const timeout = new Promise<never>((_, reject) => {
      timer = setTimeout(() => reject(new Error('模型加载超时')), 10000)
    })
    let model: Live2DModel
    try {
      model = await Promise.race([loading, timeout])
    } catch (err) {
      void loading.then(late => this.release(late), () => {})
      throw err
    } finally {
      clearTimeout(timer)
    }

    // 修复白底：Cubism 4 内部绘制遮罩时会把 gl.clearColor 设为 (1,1,1,0) 且不恢复，
    // PixiJS v8 因 _clearColorCache 缓存误以为仍是 (0,0,0,0)，导致下一帧清屏变白。
    // 每次 Live2D 渲染结束后立刻把 GL clearColor 恢复为 (0,0,0,0)。
    const origOnRender = model.onRender
    model.onRender = (renderer: Renderer) => {
      origOnRender?.(renderer)
      const gl = (renderer as WebGLRenderer).gl
      if (gl) {
        gl.clearColor(0, 0, 0, 0)
      }
    }
    return model
  }

  private attach(model: Live2DModel, modelUrl: string, character: CharacterView) {
    this.model = model
    this.modelUrl = modelUrl
    this.character = character
    this.origW = model.width || 1000
    this.origH = model.height || 1000
    model.anchor.set(0.5, 1.0)
    this.app!.stage.addChild(model)
    const { pw, ph } = this.getPhysicalSize()
    this.layoutModel(pw, ph)
  }

  // Unload textures that no remaining model uses, and wait so a reload cannot race.
  private async release(model: Live2DModel) {
    const keep = new Set(this.model && this.model !== model ? this.model.textureUrls : [])
    const urls = model.textureUrls.filter(url => url && !keep.has(url) && Assets.cache.has(url))
    model.parent?.removeChild(model)
    model.destroy()
    if (urls.length) await Assets.unload(urls).catch(err => console.warn('释放纹理失败', err))
  }

  /** Render frames until the model draws something. Works while the ticker is stopped. */
  async waitForFrame(timeout = 2000) {
    const small = document.createElement('canvas')
    small.width = small.height = 24
    const sample = small.getContext('2d', { willReadFrequently: true })
    const end = performance.now() + timeout
    while (this.app && this.model && !this.disposed) {
      this.model.update(16)
      this.app.render()
      if (!sample) return true
      try {
        sample.clearRect(0, 0, 24, 24)
        sample.drawImage(this.canvas, 0, 0, 24, 24)
        if (hasVisiblePixels(sample.getImageData(0, 0, 24, 24).data)) return true
      } catch {
        return true
      }
      if (performance.now() >= end) return false
      await new Promise(resolve => setTimeout(resolve, 30))
    }
    return false
  }

  replace(modelUrl: string, character: CharacterView) {
    const next = this.queue.then(() => this.swap(modelUrl, character))
    this.queue = next.catch(() => {})
    return next
  }

  private async swap(modelUrl: string, character: CharacterView) {
    if (!this.app || this.disposed) throw new Error('渲染器不可用')
    if (this.model && this.modelUrl === modelUrl) {
      this.character = character
      return
    }
    // Load the newcomer first so a failure leaves the current model on screen.
    const model = await this.createModel(modelUrl)
    if (this.disposed || !this.app) {
      await this.release(model)
      throw new Error('渲染器已关闭')
    }
    const previous = { model: this.model, url: this.modelUrl, character: this.character, w: this.origW, h: this.origH }
    this.faces.cancel()
    if (previous.model) this.app.stage.removeChild(previous.model)
    this.attach(model, modelUrl, character)
    this.play('idle')
    const drawn = await this.waitForFrame()
    if (this.disposed || !this.app) {
      if (previous.model) await this.release(previous.model)
      throw new Error('渲染器已关闭')
    }
    if (!drawn) {
      this.faces.cancel()
      this.model = previous.model
      this.modelUrl = previous.url
      this.character = previous.character
      this.origW = previous.w
      this.origH = previous.h
      if (previous.model) {
        this.app.stage.addChild(previous.model)
        const { pw, ph } = this.getPhysicalSize()
        this.layoutModel(pw, ph)
        this.play('idle')
      }
      await this.release(model)
      throw new Error('新角色没有画出有效画面')
    }
    if (previous.model) await this.release(previous.model)
  }

  private layoutModel(pw: number, ph: number) {
    if (!this.model) return
    // Mao 模型画布四周存在透明边距，按高度 1.15 倍贴底居中，让立绘饱满清晰、头顶留出气泡区且底部无多余空白
    const fitScale = Math.min((pw * 1.45) / this.origW, (ph * 1.15) / this.origH)
    this.model.scale.set(fitScale)
    this.model.x = pw / 2 + this.offsetX
    this.model.y = ph * 1.06
  }

  resize() {
    if (!this.app || this.disposed) return
    const { pw, ph } = this.getPhysicalSize()
    this.app.renderer.resize(pw, ph)
    this.layoutModel(pw, ph)
  }

  setVisible(visible: boolean) {
    this.power.setVisible(visible)
  }

  setMaxFps(fps: number) {
    this.power.setLimit(fps)
  }

  setVisualOffsetX(normalized: number) {
    const { pw } = this.getPhysicalSize()
    this.offsetX = normalized * pw * 0.9
    if (this.model) {
      this.model.x = pw / 2 + this.offsetX
    }
  }

  private toStagePoint(clientX: number, clientY: number) {
    const rect = this.canvas.getBoundingClientRect()
    const scaleX = rect.width ? (this.app?.screen.width ?? rect.width) / rect.width : 1
    const scaleY = rect.height ? (this.app?.screen.height ?? rect.height) / rect.height : 1
    return {
      x: (clientX - rect.left) * scaleX,
      y: (clientY - rect.top) * scaleY,
      height: this.app?.screen.height ?? rect.height,
    }
  }

  onPointerMove(clientX: number, clientY: number) {
    if (!this.model || this.sleeping) return
    const pt = this.toStagePoint(clientX, clientY)
    this.model.focus(pt.x, pt.y)
  }

  // A model released mid-load rejects its pending motion.
  private motion(group: string, index: number, priority: MotionPriority) {
    void this.model?.motion(group, index, priority).catch(() => {})
  }

  play(name: string) {
    if (!this.model || this.disposed) return
    this.sleeping = name === 'sleep'
    if (Object.prototype.hasOwnProperty.call(reactions, name)) {
      this.power.wake()
      const cue = reactions[name as Reaction]
      const face = resolveFace(this.character, name) || cue.face
      this.faces.start(face, cue.duration, 'soften' in cue ? cue.soften : undefined)
      const motion = resolveMotion(this.character, name)
      this.motion(motion.group, motion.index, MotionPriority.FORCE)
      return
    }

    const motion = resolveMotion(this.character, name)
    switch (name) {
      case 'idle':
        this.faces.start(resolveFace(this.character, 'idle') || 'exp_01')
        this.motion(motion.group, motion.index, MotionPriority.IDLE)
        break
      case 'idle_alt':
        this.faces.start(resolveFace(this.character, 'idle_alt') || (Math.random() < 0.5 ? 'exp_02' : 'exp_05'), 3800)
        this.motion(motion.group, motion.index, MotionPriority.NORMAL)
        break
      case 'drag':
        this.faces.start(resolveFace(this.character, 'drag') || 'exp_07')
        this.motion(motion.group, motion.index, MotionPriority.FORCE)
        break
      case 'walk_left':
        this.faces.start(resolveFace(this.character, 'idle') || 'exp_01')
        void this.model.lookTo(-0.7, 0)
        this.motion(motion.group, motion.index, MotionPriority.NORMAL)
        break
      case 'walk_right':
        this.faces.start(resolveFace(this.character, 'idle') || 'exp_01')
        void this.model.lookTo(0.7, 0)
        this.motion(motion.group, motion.index, MotionPriority.NORMAL)
        break
      case 'sleep':
        this.faces.start(resolveFace(this.character, 'sleep') || 'exp_03')
        this.motion(motion.group, motion.index, MotionPriority.IDLE)
        break
      default:
        this.motion(resolveMotion(this.character, 'idle').group, resolveMotion(this.character, 'idle').index, MotionPriority.IDLE)
        break
    }
  }

  hitsHead(clientX: number, clientY: number) {
    const pt = this.toStagePoint(clientX, clientY)
    const hits = this.model?.hitTest(pt.x, pt.y) ?? []
    return hits.includes('Head') || (!hits.includes('Body') && pt.y < pt.height * 0.52)
  }

  async dispose() {
    this.disposed = true
    this.faces.cancel()
    this.power.dispose()
    const model = this.model
    this.model = null
    if (model) await this.release(model)
    if (this.app) {
      this.app.destroy(false)
      this.app = null
    }
  }
}
