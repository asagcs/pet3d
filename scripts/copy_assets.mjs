import { cpSync, mkdirSync, existsSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')

function syncDir(relSrc, relDest) {
  const src = join(root, relSrc)
  const dest = join(root, relDest)
  if (!existsSync(src)) {
    console.warn(`未找到 ${relSrc}，跳过拷贝`)
    return
  }
  mkdirSync(dest, { recursive: true })
  cpSync(src, dest, { recursive: true })
  console.log(`已拷贝 ${relSrc} -> ${relDest}`)
}

syncDir('src-tauri/assets/pets', 'public/pets')
syncDir('src-tauri/assets/live2d', 'public/live2d')

// 可选后处理：
// npx @gltf-transform/cli optimize pet_raw.glb pet.glb --texture-compress webp --compress meshopt
