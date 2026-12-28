<script setup lang="ts">
defineProps<{
  text: string
  visible: boolean
  flipDown?: boolean
}>()
</script>

<template>
  <Transition name="bubble">
    <div v-if="visible && text" class="bubble" :class="{ down: flipDown }" role="status">
      <p>{{ text }}</p>
      <i class="tail" />
    </div>
  </Transition>
</template>

<style scoped>
.bubble {
  position: absolute;
  left: 50%;
  top: 4px;
  transform: translateX(-50%);
  max-width: calc(100% - 8px);
  width: max-content;
  padding: 5px clamp(3px, 4vw, 8px);
  background: #1e1f24;
  color: #e6e7ea;
  border-radius: 9px;
  box-shadow: 0 6px 18px rgba(0, 0, 0, 0.28);
  pointer-events: none;
  z-index: 5;
}
.bubble.down {
  top: auto;
  bottom: 4px;
}
.bubble p {
  margin: 0;
  font-size: clamp(10px, 7vw, 12px);
  line-height: 1.35;
  display: -webkit-box;
  -webkit-line-clamp: 3;
  -webkit-box-orient: vertical;
  overflow: hidden;
}
.tail {
  position: absolute;
  left: 50%;
  bottom: -6px;
  width: 12px;
  height: 12px;
  background: #1e1f24;
  transform: translateX(-50%) rotate(45deg);
  border-radius: 2px;
}
.bubble.down .tail {
  bottom: auto;
  top: -6px;
}
.bubble-enter-active,
.bubble-leave-active {
  transition: opacity 0.2s ease, transform 0.15s ease;
}
.bubble-enter-from {
  opacity: 0;
  transform: translateX(-50%) scale(0.85);
}
.bubble-leave-to {
  opacity: 0;
}
</style>
