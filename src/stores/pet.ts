import type { AlertKind } from '../reminderQueue'
import { defineStore } from 'pinia'
import { ref } from 'vue'

export const usePetStore = defineStore('pet', () => {
  const bubbleText = ref('')
  const bubbleKind = ref<AlertKind>()
  const bubbleVisible = ref(false)
  const dragging = ref(false)
  const menuOpen = ref(false)
  const currentAnim = ref('idle')
  let hideTimer: number | null = null

  function showBubble(text: string, ms = 2500, kind?: AlertKind) {
    bubbleKind.value = kind
    bubbleText.value = text
    bubbleVisible.value = true
    if (hideTimer) window.clearTimeout(hideTimer)
    hideTimer = window.setTimeout(() => {
      bubbleVisible.value = false
    }, ms)
  }

  function hideBubble() {
    if (hideTimer !== null) window.clearTimeout(hideTimer)
    hideTimer = null
    bubbleVisible.value = false
  }

  return {
    bubbleText,
    bubbleKind,
    bubbleVisible,
    dragging,
    menuOpen,
    currentAnim,
    showBubble,
    hideBubble,
  }
})
