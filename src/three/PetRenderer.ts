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
  private blurredAt: number | null = null
  private disposed = false
  private offsetX = 0

  constructor(canvas: HTMLCanvasElement) {
    this.canvas = canvas
    this.scene = new THREE.Scene()
    this.camera = new THREE.PerspectiveCamera(35, 1, 0.01, 10)
    this.camera.position.set(0, 0.28, 1.1)
    this.camera.lookAt(0, 0.18, 0)

    this.renderer = this.createRenderer()
    this.setupLights()
    this.bindPowerEvents()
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

  private bindPowerEvents() {
    document.addEventListener('visibilitychange', this.onVisibility)
    window.addEventListener('blur', this.onBlur)
    window.addEventListener('focus', this.onFocus)
    this.canvas.addEventListener('webglcontextlost', this.onContextLost)
    this.canvas.addEventListener('webglcontextrestored', this.onContextRestored)
  }

  private onVisibility = () => {
    if (document.hidden) {
      this.renderer.setAnimationLoop(null)
    } else if (!this.disposed) {
      this.renderer.setAnimationLoop(this.tick)
    }
  }

  private onBlur = () => {
    this.blurredAt = Date.now()
  }

  private onFocus = () => {
    this.blurredAt = null
  }

  private onContextLost = (e: Event) => {
    e.preventDefault()
    console.warn('[PetRenderer] WebGL 上下文丢失，准备重建')
    this.renderer.setAnimationLoop(null)
  }

  private onContextRestored = async () => {
    console.info('[PetRenderer] WebGL 上下文已恢复，重建渲染器')
    const maxFps = this.maxFps
    const petId = 'default'
    this.renderer.dispose()
    this.renderer = this.createRenderer()
    this.resize()
    if (this.pet) {
      this.scene.remove(this.pet.root)
      this.anim?.dispose()
    }
    await this.load(petId)
    this.setMaxFps(maxFps)
    this.renderer.setAnimationLoop(this.tick)
  }

  async load(petId = 'default') {
    const pet = await loadPet(petId)
    if (this.pet) {
      this.scene.remove(this.pet.root)
      this.anim?.dispose()
    }
    this.pet = pet
    this.scene.add(pet.root)
    this.anim = new AnimationController(pet.root, pet.clips)
    this.anim.play('idle', { loop: true })
    this.resize()
    this.renderer.setAnimationLoop(this.tick)
    return pet
  }

  setMaxFps(fps: number) {
    this.maxFps = fps === 30 ? 30 : 60
  }

  setVisualOffsetX(x: number) {
    this.offsetX = x
    if (this.pet) this.pet.root.position.x = x
  }

  getVisualOffsetX() {
    return this.offsetX
  }

  resize() {
    const w = this.canvas.clientWidth || 300
    const h = this.canvas.clientHeight || 360
    this.camera.aspect = w / h
    this.camera.updateProjectionMatrix()
    this.renderer.setSize(w, h, false)
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2))
  }

  private tick = () => {
    if (this.disposed) return
    const now = performance.now()
    let fps = this.maxFps
    if (
      this.blurredAt &&
      Date.now() - this.blurredAt > 60000 &&
      (this.anim?.state === 'idle' || this.anim?.state === 'sleeping')
    ) {
      fps = Math.max(15, Math.floor(this.maxFps / 4))
    }
    const minDelta = 1000 / fps
    if (now - this.lastFrame < minDelta) return
    this.lastFrame = now

    const dt = this.clock.getDelta()
    this.anim?.update(dt)
    if (this.pet) {
      this.pet.shadow.position.x = this.pet.root.position.x
    }
    this.renderer.render(this.scene, this.camera)
  }

  dispose() {
    this.disposed = true
    this.renderer.setAnimationLoop(null)
    this.anim?.dispose()
    this.renderer.dispose()
    document.removeEventListener('visibilitychange', this.onVisibility)
    window.removeEventListener('blur', this.onBlur)
    window.removeEventListener('focus', this.onFocus)
  }
}
