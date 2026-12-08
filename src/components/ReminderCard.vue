<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { listen } from '@tauri-apps/api/event'
import * as ipc from '../api/ipc'
import { useSettingsStore } from '../stores/settings'

const store = useSettingsStore()
const remain = ref(60)
const total = ref(60)
const hold = ref(0)
const snoozeHold = ref(0)
let holdTimer: number | null = null
let snoozeTimer: number | null = null
let unsub: (() => void) | null = null

const progress = computed(() => (total.value ? remain.value / total.value : 0))
const holdNeed = computed(() => (store.settings?.lock.requireHoldToSkip ?? true) ? 3000 : 1)

onMounted(async () => {
  await store.load()
  total.value = store.settings?.reminder.durationSeconds ?? 60
  remain.value = total.value
  unsub = await listen<{ remainSeconds: number }>('mask://tick', (e) => {
    remain.value = e.payload.remainSeconds
    if (!total.value) total.value = e.payload.remainSeconds
  })
})

onUnmounted(() => {
  unsub?.()
  stopHold()
  stopSnooze()
})

function startHold() {
  stopHold()
  const start = Date.now()
  holdTimer = window.setInterval(async () => {
    hold.value = Date.now() - start
    if (hold.value >= holdNeed.value) {
      stopHold()
      await ipc.maskCloseAll()
    }
  }, 50)
}
function stopHold() {
  if (holdTimer) clearInterval(holdTimer)
  holdTimer = null
  hold.value = 0
}

function startSnooze() {
  stopSnooze()
  const start = Date.now()
  snoozeTimer = window.setInterval(async () => {
    snoozeHold.value = Date.now() - start
    if (snoozeHold.value >= 1000) {
      stopSnooze()
      const mins = store.settings?.reminder.snoozeMinutes ?? 10
      await ipc.reminderSnooze(mins)
    }
  }, 50)
}
function stopSnooze() {
  if (snoozeTimer) clearInterval(snoozeTimer)
  snoozeTimer = null
  snoozeHold.value = 0
}
</script>

<template>
  <div class="card">
    <div class="ring" :style="{ '--p': progress }">
      <span>{{ remain }}s</span>
    </div>
    <h1>起来休息一下</h1>
    <p>看看远处，走动走动。遮罩倒计时结束后会自动关闭。</p>
    <button
      class="primary"
      @pointerdown="startHold"
      @pointerup="stopHold"
      @pointerleave="stopHold"
    >
      长按跳过
      <i :style="{ width: `${Math.min(100, (hold / holdNeed) * 100)}%` }" />
    </button>
    <button
      class="ghost"
      @pointerdown="startSnooze"
      @pointerup="stopSnooze"
      @pointerleave="stopSnooze"
    >
      稍后 {{ store.settings?.reminder.snoozeMinutes ?? 10 }} 分钟（长按 1 秒）
      <i :style="{ width: `${Math.min(100, snoozeHold)}%` }" />
    </button>
  </div>
</template>

<style scoped>
.card {
  width: min(420px, 90vw);
  padding: 28px 24px;
  background: rgba(30, 31, 36, 0.92);
  border-radius: 20px;
  text-align: center;
  box-shadow: 0 20px 60px rgba(0, 0, 0, 0.45);
}
.ring {
  --p: 1;
  width: 96px;
  height: 96px;
  margin: 0 auto 18px;
  border-radius: 50%;
  display: grid;
  place-items: center;
  background: conic-gradient(var(--accent) calc(var(--p) * 1turn), #2c2e36 0);
  mask: radial-gradient(circle 36px, transparent 98%, #000 100%);
  -webkit-mask: radial-gradient(circle 36px at center, transparent 36px, #000 37px);
  font-weight: 700;
  font-size: 18px;
}
.ring span {
  position: absolute;
}
h1 {
  margin: 0 0 8px;
  font-size: 22px;
}
p {
  margin: 0 0 20px;
  color: var(--muted);
  font-size: 13px;
  line-height: 1.5;
}
button {
  position: relative;
  overflow: hidden;
  width: 100%;
  height: 44px;
  border-radius: 12px;
  border: none;
  margin-bottom: 10px;
  font-size: 14px;
}
button i {
  position: absolute;
  left: 0;
  bottom: 0;
  height: 3px;
  background: rgba(255, 255, 255, 0.7);
}
.primary {
  background: var(--accent);
  color: #111;
  font-weight: 600;
}
.ghost {
  background: transparent;
  border: 1px solid #3a3d48;
  color: var(--text);
}
</style>
