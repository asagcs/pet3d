<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { listen } from '@tauri-apps/api/event'
import * as ipc from '../api/ipc'
import { useSettingsStore } from '../stores/settings'
import HoldButton from './HoldButton.vue'

const manual = new URLSearchParams(location.search).get('manual') === 'true'
const tips = [
  ['起来走一走', '去接杯水，顺便在房间里走一圈。'],
  ['看看窗外', '站到窗边，找一找视野里最远的地方。'],
  ['换个姿势', '站起来伸个懒腰，让肩膀自然放松。'],
  ['离开座位一会儿', '去阳台或走廊走走，回来再继续。'],
  ['给眼睛放个假', '放下手机，起身去看看身边的绿植。'],
]
const tip = tips[Number(new URLSearchParams(location.search).get('tip'))] ?? tips[0]!
const store = useSettingsStore()
const remaining = ref<number>()
const total = computed(() => store.settings?.reminder.durationSeconds ?? 60)
const seconds = computed(() => remaining.value ?? total.value)
const ratio = computed(() => seconds.value / Math.max(1, total.value))
const clock = computed(() => [Math.floor(seconds.value / 60), seconds.value % 60]
  .map(value => String(value).padStart(2, '0')).join(':'))
const hold = computed(() => store.settings?.lock.requireHoldToSkip === false ? 0 : 3000)
const delay = computed(() => store.settings?.reminder.snoozeMinutes ?? 10)
const error = ref('')
let disposed = false
let unsubscribe: (() => void) | undefined

onMounted(async () => {
  unsubscribe = await listen<{ remainSeconds: number }>('mask://tick', e => {
    remaining.value = e.payload.remainSeconds
  })
  if (disposed) return unsubscribe()
  await store.load()
})
onUnmounted(() => {
  disposed = true
  unsubscribe?.()
})

async function finish(snooze: boolean) {
  try {
    if (snooze) await ipc.reminderSnooze(delay.value)
    else await ipc.maskCloseAll()
  } catch (e) {
    error.value = String(e)
  }
}
</script>

<template>
  <section class="card">
    <div class="ring" role="timer">
      <svg viewBox="0 0 160 160" aria-hidden="true">
        <circle cx="80" cy="80" r="74" />
        <circle cx="80" cy="80" r="74" pathLength="1" :stroke-dasharray="ratio + ' 1'" />
      </svg>
      <strong>{{ clock }}</strong>
      <small>后自动关闭</small>
    </div>
    <h1>{{ tip[0] }}</h1>
    <p>{{ tip[1] }}</p>
    <HoldButton v-if="!manual" class="later" :duration="1000" @confirm="finish(true)">
      {{ delay }} 分钟后提醒我 · 长按 1 秒
    </HoldButton>
    <HoldButton class="skip" :duration="manual ? 0 : hold" @confirm="finish(false)">
      {{ manual ? '提前结束休息' : hold ? '长按 3 秒跳过' : '跳过本次休息' }}
    </HoldButton>
    <small v-if="error" role="alert">{{ error }}</small>
  </section>
</template>

<style scoped>
.card {
  width: min(408px, 92vw);
  max-height: 95vh;
  overflow: auto;
  padding: clamp(16px, 5vh, 40px) 32px 22px;
  background: #182329;
  border: 1px solid #34484d;
  border-radius: 28px;
  text-align: center;
  box-shadow: 0 24px 72px #0005;
}
.ring {
  position: relative;
  width: min(166px, 34vh);
  aspect-ratio: 1;
  margin: 0 auto 26px;
  display: flex;
  flex-direction: column;
  justify-content: center;
  gap: 3px;
}
svg {
  position: absolute;
  inset: 0;
  fill: none;
  stroke: #2d4245;
  stroke-width: 6;
  transform: rotate(-90deg);
}
circle + circle {
  stroke: #94e3cd;
  stroke-linecap: round;
  transition: stroke-dasharray 0.45s ease;
}
strong { font: 600 34px 'Segoe UI', sans-serif; font-variant-numeric: tabular-nums; }
small { color: #a9c4c4; font-size: 12px; }
h1 { margin: 0; font-size: 24px; }
p { margin: 10px 0 28px; color: #bcd0d0; font-size: 14px; }
button { width: 100%; border: 0; }
.later { background: #94e3cd; color: #123830; font-weight: 600; }
.skip { margin-top: 6px; background: transparent; color: #bcd0d0; }
button:hover { filter: brightness(1.1); }
</style>
