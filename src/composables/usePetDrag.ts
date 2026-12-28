import { onUnmounted } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { LogicalPosition } from '@tauri-apps/api/dpi'
import * as ipc from '../api/ipc'

export function usePetDrag(opts: {
  onDragStart?: () => void
  onDragEnd?: () => void
  isInteractiveTarget?: (el: EventTarget | null) => boolean
}) {
  let down: { x: number; y: number } | null = null
  let dragging = false
  let suppressClickUntil = 0

  async function onPointerDown(e: PointerEvent) {
    if (e.button !== 0) return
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
        const scale = await win.scaleFactor()
        const x = Math.round(pos.x / scale)
        const y = Math.round(pos.y / scale)
        // 越界吸附：若超出任一显示器，交给下一次 place；此处先存
        await ipc.petSavePosition(x, y)
        // 简单吸附：负坐标拉回
        if (x < -20 || y < -20) {
          await win.setPosition(new LogicalPosition(Math.max(0, x), Math.max(0, y)))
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
