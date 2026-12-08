import * as THREE from 'three'
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js'

export interface LoadedPet {
  root: THREE.Group
  clips: THREE.AnimationClip[]
  shadow: THREE.Mesh
}

function makeShadow(): THREE.Mesh {
  const canvas = document.createElement('canvas')
  canvas.width = 128
  canvas.height = 128
  const ctx = canvas.getContext('2d')!
  const g = ctx.createRadialGradient(64, 64, 8, 64, 64, 60)
  g.addColorStop(0, 'rgba(0,0,0,0.35)')
  g.addColorStop(1, 'rgba(0,0,0,0)')
  ctx.fillStyle = g
  ctx.fillRect(0, 0, 128, 128)
  const tex = new THREE.CanvasTexture(canvas)
  const mat = new THREE.MeshBasicMaterial({
    map: tex,
    transparent: true,
    depthWrite: false,
  })
  const mesh = new THREE.Mesh(new THREE.PlaneGeometry(0.45, 0.45), mat)
  mesh.rotation.x = -Math.PI / 2
  mesh.position.y = 0.001
  return mesh
}

function normalizeHeight(root: THREE.Object3D, target = 0.35) {
  const box = new THREE.Box3().setFromObject(root)
  const size = new THREE.Vector3()
  box.getSize(size)
  if (size.y < 1e-6) return
  const s = target / size.y
  root.scale.multiplyScalar(s)
  const box2 = new THREE.Box3().setFromObject(root)
  root.position.y -= box2.min.y
}

function makeClip(
  name: string,
  tracks: THREE.KeyframeTrack[],
  duration: number,
): THREE.AnimationClip {
  return new THREE.AnimationClip(name, duration, tracks)
}

/** 程序化占位桌宠：圆滚豆 + 合成动画 */
export function createProceduralPet(): LoadedPet {
  const root = new THREE.Group()
  root.name = 'procedural_pet'

  const bodyMat = new THREE.MeshStandardMaterial({
    color: 0x7aa2ff,
    roughness: 0.75,
    metalness: 0,
  })
  const accentMat = new THREE.MeshStandardMaterial({
    color: 0xffc8a8,
    roughness: 0.7,
    metalness: 0,
  })
  const eyeMat = new THREE.MeshStandardMaterial({
    color: 0x1a1b1f,
    roughness: 0.4,
    metalness: 0,
  })

  const body = new THREE.Mesh(new THREE.SphereGeometry(0.18, 32, 32), bodyMat)
  body.name = 'body'
  body.position.y = 0.18
  root.add(body)

  const belly = new THREE.Mesh(new THREE.SphereGeometry(0.12, 24, 24), accentMat)
  belly.position.set(0, 0.14, 0.1)
  root.add(belly)

  const earL = new THREE.Mesh(new THREE.SphereGeometry(0.06, 16, 16), bodyMat)
  earL.position.set(-0.12, 0.32, 0)
  const earR = earL.clone()
  earR.position.x = 0.12
  root.add(earL, earR)

  const eyeL = new THREE.Mesh(new THREE.SphereGeometry(0.025, 12, 12), eyeMat)
  eyeL.position.set(-0.06, 0.22, 0.15)
  const eyeR = eyeL.clone()
  eyeR.position.x = 0.06
  root.add(eyeL, eyeR)

  const cheekL = new THREE.Mesh(
    new THREE.SphereGeometry(0.03, 12, 12),
    new THREE.MeshStandardMaterial({ color: 0xff8fa3, roughness: 0.8 }),
  )
  cheekL.position.set(-0.1, 0.16, 0.12)
  const cheekR = cheekL.clone()
  cheekR.position.x = 0.1
  root.add(cheekL, cheekR)

  normalizeHeight(root, 0.35)

  // 用 root 的 scale / rotation / position 做关键帧
  const idle = makeClip(
    'idle',
    [
      new THREE.VectorKeyframeTrack(
        '.scale',
        [0, 2, 4],
        [1, 1, 1, 1.04, 0.97, 1.04, 1, 1, 1],
      ),
      new THREE.NumberKeyframeTrack('.rotation[y]', [0, 2, 4], [0, 0.08, 0]),
    ],
    4,
  )
  const idleAlt = makeClip(
    'idle_alt',
    [
      new THREE.NumberKeyframeTrack('.rotation[z]', [0, 0.5, 1, 1.5, 2], [0, 0.12, 0, -0.12, 0]),
    ],
    2,
  )
  const walkL = makeClip(
    'walk_left',
    [
      new THREE.VectorKeyframeTrack('.position', [0, 0.4, 0.8], [-0.05, 0, 0, -0.1, 0.02, 0, -0.05, 0, 0]),
    ],
    0.8,
  )
  const walkR = makeClip(
    'walk_right',
    [
      new THREE.VectorKeyframeTrack('.position', [0, 0.4, 0.8], [0.05, 0, 0, 0.1, 0.02, 0, 0.05, 0, 0]),
    ],
    0.8,
  )
  const sleep = makeClip(
    'sleep',
    [
      new THREE.NumberKeyframeTrack('.rotation[z]', [0, 1], [0, 0.35]),
      new THREE.VectorKeyframeTrack('.scale', [0, 1], [1, 1, 1, 1.02, 0.95, 1.02]),
    ],
    2,
  )
  const clickHappy = makeClip(
    'click_happy',
    [
      new THREE.VectorKeyframeTrack(
        '.scale',
        [0, 0.2, 0.5, 0.8],
        [1, 1, 1, 1.15, 1.15, 0.9, 1.05, 1.05, 1.05, 1, 1, 1],
      ),
    ],
    0.8,
  )
  const clickAnnoyed = makeClip(
    'click_annoyed',
    [
      new THREE.NumberKeyframeTrack('.rotation[y]', [0, 0.1, 0.2, 0.3, 0.5], [0, 0.3, -0.3, 0.2, 0]),
    ],
    0.5,
  )
  const drag = makeClip(
    'drag',
    [
      new THREE.VectorKeyframeTrack('.scale', [0, 0.5, 1], [1, 1.1, 0.9, 0.95, 1.15, 0.95, 1, 1.1, 0.9]),
    ],
    1,
  )
  const remind = makeClip(
    'remind',
    [
      new THREE.NumberKeyframeTrack('.rotation[z]', [0, 0.3, 0.6, 0.9, 1.5], [0, 0.25, -0.25, 0.2, 0]),
      new THREE.VectorKeyframeTrack('.position', [0, 0.4, 0.8, 1.5], [0, 0, 0, 0, 0.08, 0, 0, 0, 0, 0, 0, 0]),
    ],
    1.5,
  )
  const stretch = makeClip(
    'stretch',
    [
      new THREE.VectorKeyframeTrack('.scale', [0, 0.5, 1.2], [1, 1, 1, 1.2, 0.85, 1.05, 1, 1, 1]),
    ],
    1.2,
  )

  const shadow = makeShadow()
  root.add(shadow)

  return {
    root,
    clips: [idle, idleAlt, walkL, walkR, sleep, clickHappy, clickAnnoyed, drag, remind, stretch],
    shadow,
  }
}

export async function loadPet(id = 'default'): Promise<LoadedPet> {
  const candidates = [
    `/pets/${id}/pet.glb`,
    `pets/${id}/pet.glb`,
  ]
  const loader = new GLTFLoader()
  for (const url of candidates) {
    try {
      const gltf = await loader.loadAsync(url)
      const root = new THREE.Group()
      root.add(gltf.scene)
      normalizeHeight(root, 0.35)
      const shadow = makeShadow()
      root.add(shadow)
      const clips = gltf.animations?.length ? gltf.animations : createProceduralPet().clips
      if (!gltf.animations?.length) {
        console.warn('[PetModel] GLB 无动画，使用合成 clip')
      }
      return { root, clips, shadow }
    } catch {
      // try next
    }
  }
  console.warn('[PetModel] 未找到 GLB，使用程序化占位模型')
  return createProceduralPet()
}
