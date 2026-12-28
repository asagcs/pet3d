import { watch, type Ref } from 'vue'
import * as ipc from '../api/ipc'
import { computeHitArea } from '../live2d/HitArea'

export function useClickThrough(opts: {
  enabled: Ref<boolean>
  width: Ref<number>
  height: Ref<number>
  dragging: Ref<boolean>
  menuOpen: Ref<boolean>
}) {
  async function sync() {
    if (!opts.enabled.value) {
      await ipc.petSetIgnoreCursor(false)
      return
    }
    if (opts.dragging.value || opts.menuOpen.value) {
      await ipc.petSetIgnoreCursor(false)
      return
    }
    const hit = computeHitArea(opts.width.value, opts.height.value)
    await ipc.petSetHitArea(hit.cx, hit.cy, hit.r)
    // 交回 Rust 30Hz 命中圆轮询，确保圈外透明区域正常穿透
    await ipc.petSetIgnoreCursor(null)
  }

  watch(
    [
      opts.enabled,
      opts.width,
      opts.height,
      opts.dragging,
      opts.menuOpen,
    ],
    () => {
      void sync()
    },
    { immediate: true },
  )

  return { sync }
}
