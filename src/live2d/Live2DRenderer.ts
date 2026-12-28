import type { FrameProbe } from '../FrameProbe'
import { RenderPower } from '../RenderPower'
import { Application, type Renderer, type WebGLRenderer } from 'pixi.js'
import { Live2DModel, MotionPriority } from '@jannchie/pixi-live2d-display/cubism4'

export type Live2DClickKind = 'tap_head' | 'click_happy' | 'click_annoyed'

/**
 * Live2D 渲染器与动作/表情状态机（默认使用官方免费模型 Mao）
 *
 * Mao 资产映射：
 * - Motions.Idle:    [0] mtn_01 (标准呼吸待机), [1] sample_01 (待机变体)
 * - Motions.TapBody: [0] mtn_02 (点头互动),     [1] mtn_03 (惊讶挥手),
 *                    [2] mtn_04 (开心摆动),     [3] special_01 (魔法庆祝/提醒),
 *                    [4] special_02 (不耐/认真), [5] special_03 (放松/伸展)
 * - Expressions:
 *   exp_01 自然 | exp_02 眯眼笑 | exp_03 闭眼睡觉 | exp_04 星星眼开心
 *   exp_05 委屈 | exp_06 害羞脸红 | exp_07 惊讶瞪眼 | exp_08 生气鼓嘴
 */
export class Live2DRenderer {
  private app: Application | null = null
  private model: Live2DModel | null = null
  private canvas: HTMLCanvasElement
  private power: RenderPower
  private disposed = false
  private clickTimes: number[] = []
  private tapCycle = 0
  private offsetX = 0
  private origW = 1000
  private origH = 1000
  private expResetTimer: number | null = null
  private sleeping = false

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

  async load(modelUrl = '/live2d/models/Mao/Mao.model3.json') {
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
    })
    if (this.disposed) {
      app.destroy(false)
      return
    }
    this.app = app
    this.power.refresh()

    const model = await Live2DModel.from(modelUrl, {
      ticker: app.ticker,
      autoFocus: false,
      autoHitTest: false,
    })
    if (this.disposed) {
      model.destroy()
      return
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

    this.model = model
    this.origW = model.width || 1000
    this.origH = model.height || 1000
    model.anchor.set(0.5, 1.0)
    app.stage.addChild(model)
    app.renderer.runners.postrender.add({ postrender: () => this.probe.rendered(this.canvas) })
    this.layoutModel(pw, ph)
    this.play('idle')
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

  private setExpression(name: string, autoResetMs?: number) {
    if (!this.model) return
    if (this.expResetTimer) {
      window.clearTimeout(this.expResetTimer)
      this.expResetTimer = null
    }
    void this.model.expression(name)
    if (autoResetMs && autoResetMs > 0) {
      this.expResetTimer = window.setTimeout(() => {
        if (!this.sleeping && this.model && !this.disposed) {
          void this.model.expression('exp_01')
        }
      }, autoResetMs)
    }
  }

  play(name: string) {
    if (['remind', 'stretch', 'finish'].includes(name)) this.power.wake()
    if (!this.model) return
    if (name !== 'sleep') {
      this.sleeping = false
    }

    switch (name) {
      case 'idle':
        this.setExpression('exp_01')
        void this.model.motion('Idle', 0, MotionPriority.IDLE)
        break
      case 'idle_alt':
        this.setExpression(Math.random() < 0.5 ? 'exp_02' : 'exp_05', 3800)
        void this.model.motion('Idle', 1, MotionPriority.NORMAL)
        break
      case 'tap_head':
        this.setExpression(Math.random() < 0.55 ? 'exp_06' : 'exp_02', 3200)
        void this.model.motion('TapBody', 0, MotionPriority.NORMAL)
        break
      case 'click_happy': {
        const idx = this.tapCycle % 3
        this.tapCycle += 1
        this.setExpression(idx === 2 ? 'exp_04' : 'exp_02', 3200)
        void this.model.motion('TapBody', idx, MotionPriority.NORMAL)
        break
      }
      case 'click_annoyed':
        this.setExpression('exp_08', 4200)
        void this.model.motion('TapBody', 4, MotionPriority.FORCE)
        break
      case 'drag':
        this.setExpression('exp_07')
        void this.model.motion('TapBody', 1, MotionPriority.FORCE)
        break
      case 'remind':
        this.setExpression('exp_04', 6000)
        void this.model.motion('TapBody', 3, MotionPriority.FORCE)
        break
      case 'stretch':
        this.setExpression('exp_02', 4500)
        void this.model.motion('TapBody', 5, MotionPriority.NORMAL)
        break
      case 'finish':
        this.setExpression('exp_04', 4500)
        void this.model.motion('TapBody', 3, MotionPriority.FORCE)
        break
      case 'walk_left':
        this.setExpression('exp_01')
        void this.model.lookTo(-0.7, 0)
        void this.model.motion('TapBody', 2, MotionPriority.NORMAL)
        break
      case 'walk_right':
        this.setExpression('exp_01')
        void this.model.lookTo(0.7, 0)
        void this.model.motion('TapBody', 2, MotionPriority.NORMAL)
        break
      case 'sleep':
        this.sleeping = true
        this.setExpression('exp_03')
        void this.model.motion('Idle', 0, MotionPriority.IDLE)
        break
      default:
        void this.model.motion('Idle', 0, MotionPriority.IDLE)
        break
    }
  }

  onClick(clientX: number, clientY: number): Live2DClickKind {
    const now = Date.now()
    this.clickTimes = this.clickTimes.filter((t) => now - t < 3000)
    this.clickTimes.push(now)
    if (this.clickTimes.length >= 5) {
      this.clickTimes = []
      this.play('click_annoyed')
      return 'click_annoyed'
    }

    const pt = this.toStagePoint(clientX, clientY)
    const hits = this.model?.hitTest(pt.x, pt.y) ?? []
    if (hits.includes('Head') || (!hits.includes('Body') && pt.y < pt.height * 0.52)) {
      this.play('tap_head')
      return 'tap_head'
    }
    this.play('click_happy')
    return 'click_happy'
  }

  dispose() {
    this.disposed = true
    if (this.expResetTimer) {
      window.clearTimeout(this.expResetTimer)
      this.expResetTimer = null
    }
    this.power.dispose()
    if (this.model) {
      this.model.destroy()
      this.model = null
    }
    if (this.app) {
      this.app.destroy(false)
      this.app = null
    }
  }
}
