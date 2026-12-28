import { disposeModel } from './disposeModel'
import type { FrameProbe } from '../FrameProbe'
import { RenderPower } from '../RenderPower'
import * as THREE from 'three'
import { AnimationController } from './AnimationController'
import { loadPet, type LoadedPet } from './PetModel'

export class PetRenderer {
  renderer: THREE.WebGLRenderer
  scene: THREE.Scene
  camera: THREE.PerspectiveCamera
  anim: AnimationController | null = null
  pet: LoadedPet | null = null
  private canvas: HTMLCanvasElement
  private clock = new THREE.Clock()
  private maxFps = 60
  private lastFrame = 0
  private power: RenderPower
  private active = false
  private disposed = false
  private offsetX = 0

  constructor(canvas: HTMLCanvasElement, private probe: FrameProbe) {
    this.canvas = canvas
    this.scene = new THREE.Scene()
    this.camera = new THREE.PerspectiveCamera(35, 1, 0.01, 10)
    // 贴近角色并略抬高视点，让模型脚底紧贴画布下方、上方留出气泡空间，消除下部大片空白
    this.camera.position.set(0, 0.27, 0.88)
    this.camera.lookAt(0, 0.23, 0)

    this.renderer = this.createRenderer()
    this.setupLights()
    this.power = new RenderPower(fps => {
      this.maxFps = fps
      const active = fps > 0 && !!this.pet && !this.renderer.getContext().isContextLost()
      if (active === this.active) return
      this.active = active
      if (active) this.clock.start()
      this.renderer.setAnimationLoop(active ? this.tick : null)
    })
    this.canvas.addEventListener('webglcontextlost', this.onContextLost)
    this.canvas.addEventListener('webglcontextrestored', this.onContextRestored)
  }

  private createRenderer() {
    const renderer = new THREE.WebGLRenderer({
      canvas: this.canvas,
      alpha: true,
      antialias: true,
      powerPreference: 'low-power',
    })
    renderer.setClearAlpha(0)
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2))
    renderer.shadowMap.enabled = false
    renderer.outputColorSpace = THREE.SRGBColorSpace
    renderer.toneMapping = THREE.NoToneMapping
    return renderer
  }

  private setupLights() {
    const hemi = new THREE.HemisphereLight(0xffffff, 0x444466, 1.1)
    const dir = new THREE.DirectionalLight(0xffffff, 1.2)
    dir.position.set(1, 2, 1.5)
    dir.castShadow = false
    this.scene.add(hemi, dir)
  }

  private onContextLost = (e: Event) => {
    e.preventDefault()
    console.warn('[PetRenderer] WebGL 上下文丢失，准备重建')
    this.active = false
    this.renderer.setAnimationLoop(null)
  }

  private onContextRestored = async () => {
    console.info('[PetRenderer] WebGL 上下文已恢复，重建渲染器')
    const petId = 'default'
    this.renderer.dispose()
    this.renderer = this.createRenderer()
    this.resize()
    await this.load(petId)
  }

  async load(petId = 'default') {
    const pet = await loadPet(petId)
    if (this.disposed) {
      disposeModel(pet.root)
      return
    }
    this.releaseModel()
    this.pet = pet
    this.scene.add(pet.root)
    this.anim = new AnimationController(pet.root, pet.clips)
    this.anim.play('idle', { loop: true })
    this.resize()
    this.power.refresh()
    return pet
  }

  setVisible(visible: boolean) {
    this.power.setVisible(visible)
  }

  setMaxFps(fps: number) {
    this.power.setLimit(fps)
  }

  setVisualOffsetX(x: number) {
    this.offsetX = x
    if (this.pet) this.pet.root.position.x = x
  }

  getVisualOffsetX() {
    return this.offsetX
  }

  resize() {
    const w = this.canvas.clientWidth || 136
    const h = this.canvas.clientHeight || 160
    this.camera.aspect = w / h
    this.camera.updateProjectionMatrix()
    this.renderer.setSize(w, h, false)
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2))
  }

  private tick = () => {
    if (this.disposed) return
    const now = performance.now()
    const fps = this.anim?.state === 'reminding' ? Math.max(30, this.maxFps) : this.maxFps
    const minDelta = 1000 / fps
    if (now - this.lastFrame < minDelta) return
    this.lastFrame = now

    const dt = this.clock.getDelta()
    this.anim?.update(dt)
    if (this.pet) {
      this.pet.shadow.position.x = this.pet.root.position.x
    }
    this.renderer.render(this.scene, this.camera)
    this.probe.rendered(this.canvas)
  }

  private releaseModel() {
    this.anim?.dispose()
    this.anim = null
    if (!this.pet) return
    this.scene.remove(this.pet.root)
    disposeModel(this.pet.root)
    this.pet = null
  }

  dispose() {
    this.disposed = true
    this.renderer.setAnimationLoop(null)
    this.releaseModel()
    this.renderer.dispose()
    this.power.dispose()
    this.canvas.removeEventListener('webglcontextlost', this.onContextLost)
    this.canvas.removeEventListener('webglcontextrestored', this.onContextRestored)
  }
}
