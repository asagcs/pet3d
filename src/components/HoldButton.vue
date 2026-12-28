<script setup lang="ts">
import { onUnmounted, ref } from 'vue'

const props = defineProps<{ duration: number }>()
const emit = defineEmits<{ confirm: [] }>()
const progress = ref(0)
let frame: number | undefined

function cancel() {
  cancelAnimationFrame(frame ?? 0)
  frame = undefined
  progress.value = 0
}

function start() {
  if (frame !== undefined || !props.duration) return
  const since = performance.now()
  function tick() {
    progress.value = Math.min(1, (performance.now() - since) / props.duration)
    if (progress.value < 1) {
      frame = requestAnimationFrame(tick)
    } else {
      cancel()
      emit('confirm')
    }
  }
  tick()
}

onUnmounted(cancel)
</script>

<template>
  <button type="button"
    @pointerdown="$event.button === 0 && start()"
    @pointerup="cancel" @pointerleave="cancel" @pointercancel="cancel"
    @keydown.space="!$event.repeat && start()" @keydown.enter="!$event.repeat && start()"
    @keyup="cancel" @blur="cancel" @click="!duration && emit('confirm')">
    <slot />
    <i :style="{ transform: 'scaleX(' + progress + ')' }" />
  </button>
</template>

<style scoped>
button {
  position: relative;
  overflow: hidden;
  min-height: 46px;
  border-radius: 14px;
  font-size: 14px;
  touch-action: none;
  user-select: none;
}
i {
  position: absolute;
  inset: auto 0 0;
  height: 4px;
  background: currentColor;
  transform-origin: left;
}
</style>
