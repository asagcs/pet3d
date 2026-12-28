import { onUnmounted, ref } from 'vue'

export function useHoverMenu(blocked: () => boolean) {
  const open = ref(false)
  let timer: number | undefined
  function close() {
    clearTimeout(timer)
    open.value = false
  }
  function enter(e: PointerEvent) {
    close()
    if (e.buttons || blocked()) return
    timer = window.setTimeout(() => {
      if (!blocked()) open.value = true
    }, 850)
  }
  onUnmounted(close)
  return { open, close, enter }
}
