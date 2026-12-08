import { defineStore } from 'pinia'
import { ref } from 'vue'

export const usePetStore = defineStore('pet', () => {
  const bubbleText = ref('')
  const bubbleVisible = ref(false)
  const dragging = ref(false)
  const menuOpen = ref(false)
  const currentAnim = ref('idle')
  let hideTimer: number | null = null

  function showBubble(text: string, ms = 2500) {
    bubbleText.value = text
    bubbleVisible.value = true
    if (hideTimer) window.clearTimeout(hideTimer)
    hideTimer = window.setTimeout(() => {
      bubbleVisible.value = false
    }, ms)
  }

  function hideBubble() {
    bubbleVisible.value = false
  }

  return {
    bubbleText,
    bubbleVisible,
    dragging,
    menuOpen,
    currentAnim,
    showBubble,
    hideBubble,
  }
})
