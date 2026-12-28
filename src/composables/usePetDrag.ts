import { onUnmounted } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { PhysicalPosition } from '@tauri-apps/api/dpi'
import * as ipc from '../api/ipc'

export function usePetDrag(opts: {
  onDragStart?: () => void
  onDragEnd?: () => void
  isInteractiveTarget?: (el: EventTarget | null) => boolean
  locked?: () => boolean
}) {
  let down: { x: number; y: number } | null = null
  let dragging = false
  let suppressClickUntil = 0

  async function onPointerDown(e: PointerEvent) {
    if (e.button !== 0) return
    if (opts.locked?.()) return
    if (opts.isInteractiveTarget?.(e.target)) return
    down = { x: e.clientX, y: e.clientY }
    dragging = false
  }

  async function onPointerMove(e: PointerEvent) {
    if (down && !(e.buttons & 1)) return onPointerUp()
    if (!down || dragging) return
    const dx = e.clientX - down.x
    const dy = e.clientY - down.y
    if (Math.hypot(dx, dy) > 4) {
      dragging = true
      opts.onDragStart?.()
      try {
        await getCurrentWindow().startDragging()
      } catch (err) {
        console.warn('拖拽失败', err)
        await onPointerUp()
      }
    }
  }

  async function onPointerUp() {
    down = null
    if (dragging) {
      dragging = false
      opts.onDragEnd?.()
      suppressClickUntil = Date.now() + 200
      try {
        const win = getCurrentWindow()
        const pos = await win.outerPosition()
        const saved = await ipc.petSavePosition(pos.x, pos.y)
        if (saved.x != null && saved.y != null && (saved.x !== pos.x || saved.y !== pos.y)) {
          await win.setPosition(new PhysicalPosition(saved.x, saved.y))
        }
      } catch (e) {
        console.warn('保存位置失败', e)
      }
    }
  }

  // Windows may consume pointerup while moving a native window.
  window.addEventListener('blur', onPointerUp)
  window.addEventListener('pointercancel', onPointerUp)
  onUnmounted(() => {
    window.removeEventListener('blur', onPointerUp)
    window.removeEventListener('pointercancel', onPointerUp)
  })

  function shouldSuppressClick() {
    return Date.now() < suppressClickUntil
  }

  return { onPointerDown, onPointerMove, onPointerUp, shouldSuppressClick }
}
