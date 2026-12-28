<script setup lang="ts">
import { listen } from '@tauri-apps/api/event'
import { onMounted, onUnmounted } from 'vue'

const emit = defineEmits<{
  action: [action: string]
}>()

let disposed = false
let unsub: (() => void) | null = null
onMounted(async () => {
  unsub = await listen<{ action: string }>('tray://action', (e) => {
    emit('action', e.payload.action)
  })
  if (disposed) unsub()
})
onUnmounted(() => {
  disposed = true
  unsub?.()
})
</script>

<template>
  <span style="display: none" />
</template>
