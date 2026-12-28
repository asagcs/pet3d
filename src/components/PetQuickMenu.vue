<script setup lang="ts">
import { computed, onUnmounted, ref } from 'vue'
import type { ReminderStatus } from '../api/types'
import * as ipc from '../api/ipc'
import { reminderDisplay } from '../reminderDisplay'

const props = defineProps<{ status?: ReminderStatus | null; mood: string }>()
const emit = defineEmits<{ close: []; whisper: [] }>()
const now = ref(Date.now())
const timer = window.setInterval(() => { now.value = Date.now() }, 1000)
onUnmounted(() => clearInterval(timer))
const display = computed(() => reminderDisplay(props.status ?? undefined, now.value))
const progress = computed(() => {
  const s = props.status
  if (!s?.nextAt) return 0
  return Math.max(0, Math.min(1, 1 - (s.nextAt - now.value / 1000) / (60 * s.intervalMinutes)))
})
const error = ref('')
const busy = ref(false)
async function run(action: () => Promise<void>) {
  if (busy.value) return
  busy.value = true
  try {
    await action()
    emit('close')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <section @pointerdown.stop @pointerup.stop @pointermove.stop @click.stop @dblclick.stop
    @wheel.stop @keydown.esc="emit('close')">
    <header>{{ mood }} <button aria-label="收起" @click="emit('close')">×</button></header>
    <strong>久坐提醒 · {{ display.title }}</strong>
    <small>{{ error || display.detail }}</small>
    <progress :value="progress" max="1" aria-label="本轮计时进度" />
    <div>
      <button title="全屏倒计时，可提前结束" @click="run(ipc.maskShow)">立即休息</button>
      <button :disabled="!status?.enabled" @click="run(() => ipc.reminderQuiet(status?.quietUntil ? 'resume' : '30m'))">
        {{ status?.quietUntil ? '恢复提醒' : '免扰 30 分' }}
      </button>
      <button @click="run(ipc.quickTask)">＋ 待办</button>
      <button @click="emit('close'); emit('whisper')">悄悄话</button>
    </div>
  </section>
</template>

<style scoped>
section { position:absolute; inset:0; z-index:20; container-type:size; display:flex; flex-direction:column;
  justify-content:center; background:#112128f5; color:#f2faf9; border-radius:8vw; padding:6vw; gap:3vw; }
header { display:flex; justify-content:space-between; align-items:center; color:#86e6cc; font-size:7vw; }
strong { font-size:7.4vw }
small { font-size:6vw; color:#ccdada; font-variant-numeric:tabular-nums }
progress { width:100%; height:3vw; accent-color:#66dfbd }
div { display:grid; grid-template-columns:1fr 1fr; gap:2vw }
button { background:#294049; color:inherit; border:0; border-radius:3vw; font-size:6.6vw; padding:4vw 1vw; cursor:pointer }
header button { padding:0 3vw; font-size:9vw }
button:hover { background:#41616c }
button:disabled { opacity:.5 }
div button:first-child { background:#80e0c4; color:#102c2b }
</style>
