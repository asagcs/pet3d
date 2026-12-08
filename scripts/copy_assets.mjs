import { cpSync, mkdirSync, existsSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const src = join(root, 'src-tauri', 'assets', 'pets')
const dest = join(root, 'public', 'pets')

if (!existsSync(src)) {
  console.warn('未找到 src-tauri/assets/pets，跳过拷贝')
  process.exit(0)
}

mkdirSync(dest, { recursive: true })
cpSync(src, dest, { recursive: true })
console.log('已拷贝 pets 资源到 public/pets')

// 可选后处理：
// npx @gltf-transform/cli optimize pet_raw.glb pet.glb --texture-compress webp --compress meshopt
