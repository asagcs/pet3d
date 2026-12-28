<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { listen } from '@tauri-apps/api/event'
import { reminderDisplay } from '../reminderDisplay'
import { useSettingsStore } from '../stores/settings'
import * as ipc from '../api/ipc'
import type { ReminderStatus } from '../api/types'

const emit = defineEmits<{ error: [message: string] }>()
const status = ref<ReminderStatus>()
const now = ref(Date.now())
let timer: number | undefined
let disposed = false
let unsubscribe: (() => void) | undefined

const store = useSettingsStore()
const busy = ref(false)
const display = computed(() => reminderDisplay(status.value, now.value))

function update(value: ReminderStatus) {
  status.value = value
  if (store.settings) store.settings.reminder.enabled = value.enabled
}

async function apply(action: () => Promise<unknown>) {
  if (!status.value || busy.value) return
  busy.value = true
  try {
    await action()
    update(await ipc.reminderStatus())
  } catch (e) {
    emit('error', String(e))
  } finally {
    busy.value = false
  }
}

function toggle() {
  const enabled = !status.value?.enabled
  void apply(() => store.patch({ reminder: { enabled } }))
}

function change(event: Event) {
  const select = event.target as HTMLSelectElement
  const preset = select.value as ipc.QuietPreset
  select.value = ''
  void apply(() => ipc.reminderQuiet(preset))
}

onMounted(async () => {
  timer = window.setInterval(() => { now.value = Date.now() }, 1000)
  try {
    unsubscribe = await listen<ReminderStatus>('reminder://state', e => update(e.payload))
    if (disposed) return unsubscribe()
    update(await ipc.reminderStatus())
  } catch (e) {
    emit('error', String(e))
  }
})
onUnmounted(() => {
  disposed = true
  clearInterval(timer)
  unsubscribe?.()
})
</script>

<template>
  <section class="bar" :class="display.tone" aria-label="久坐提醒状态">
    <div class="row">
      <strong>久坐提醒</strong>
      <button class="resume" :disabled="!status || busy || status.resting" title="打开全屏倒计时，可提前结束"
        @click="apply(ipc.maskShow)">{{ status?.resting ? '休息中' : '立即休息' }}</button>
      <button class="toggle" role="switch" aria-label="久坐提醒"
        :aria-checked="!!status?.enabled" :disabled="!status || busy"
        :title="status?.enabled ? '关闭久坐提醒' : '开启久坐提醒'" @click="toggle">
        <span aria-live="polite">{{ display.title }}</span>
        <i aria-hidden="true" />
      </button>
    </div>
    <div class="row detail">
      <span>{{ display.detail }}</span>
      <button v-if="status?.enabled && status.quietUntil" class="resume" :disabled="busy"
        @click="apply(() => ipc.reminderQuiet('resume'))">结束免打扰</button>
      <select v-else-if="status?.enabled" aria-label="临时免打扰" :disabled="busy" @change="change">
        <option value="" disabled selected>免打扰</option>
        <option value="30m">30 分钟</option>
        <option value="1h">1 小时</option>
        <option value="tomorrow">直到明天</option>
      </select>
    </div>
  </section>
</template>

<style scoped>
.bar {
  --signal: #bcc3cd;
  margin: 12px 0 3px;
  background: var(--card);
  border-radius: 14px;
  padding: 10px 13px;
}
.on { --signal: var(--accent); background: #1b302e; }
.paused { --signal: #ffca80; background: #302a23; }
.row, .toggle { display: flex; align-items: center; gap: 7px; }
.row { justify-content: space-between; }
strong { font-size: 15px; }
.toggle { padding: 4px 0; background: transparent; border: none; color: var(--signal); font-size: 14px; font-weight: 600; }
i { display: block; background: #56616d; border-radius: 12px; width: 37px; padding: 3px; }
i::after { content: ''; display: block; width: 15px; height: 15px; border-radius: 50%; background: #fff; }
[aria-checked=true] i { background: var(--signal); }
[aria-checked=true] i::after { transform: translateX(16px); background: #142320; }
.detail { min-height: 26px; margin-top: 3px; font-size: 13px; color: #c4cdd4; font-variant-numeric: tabular-nums; }
select, .resume { background: #121a20; color: var(--text); border: none; border-radius: 7px; padding: 5px 7px; font-size: 12px; }
</style>
