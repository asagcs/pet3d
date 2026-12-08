import { watch, type Ref } from 'vue'
import * as ipc from '../api/ipc'
import { computeHitArea, expandForBubble } from '../three/HitArea'

export function useClickThrough(opts: {
  enabled: Ref<boolean>
  width: Ref<number>
  height: Ref<number>
  scale: Ref<number>
  bubbleVisible: Ref<boolean>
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
    let hit = computeHitArea(opts.width.value, opts.height.value, opts.scale.value)
    if (opts.bubbleVisible.value) {
      hit = expandForBubble(hit)
      await ipc.petSetIgnoreCursor(false)
    }
    await ipc.petSetHitArea(hit.cx, hit.cy, hit.r)
  }

  watch(
    [
      opts.enabled,
      opts.width,
      opts.height,
      opts.scale,
      opts.bubbleVisible,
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
