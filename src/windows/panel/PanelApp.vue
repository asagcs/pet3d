<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { listen } from '@tauri-apps/api/event'
import TaskList from '../../components/TaskList.vue'
import SettingsForm from '../../components/SettingsForm.vue'
import TrayMenuBridge from '../../components/TrayMenuBridge.vue'
import Toast from '../../components/Toast.vue'
import * as ipc from '../../api/ipc'
import type { ReminderStatus } from '../../api/types'

const tab = ref<'todo' | 'done' | 'settings'>('todo')
const reminder = ref<ReminderStatus | null>(null)
const countdown = ref('')
const toastRef = ref<InstanceType<typeof Toast> | null>(null)
let tickTimer: number | null = null
let unsub: (() => void) | null = null

const tabs = [
  { id: 'todo' as const, label: '待办' },
  { id: 'done' as const, label: '已完成' },
  { id: 'settings' as const, label: '设置' },
]

function formatCountdown(nextAt: number | null) {
  if (!nextAt) return '提醒未运行'
  const remain = Math.max(0, nextAt - Math.floor(Date.now() / 1000))
  const m = Math.floor(remain / 60)
  const s = remain % 60
  const t = new Date(nextAt * 1000)
  const hh = t.toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit' })
  return `下次提醒：${hh}（剩 ${m} 分 ${s} 秒）`
}

function refreshCountdown() {
  countdown.value = formatCountdown(reminder.value?.nextAt ?? null)
}

onMounted(async () => {
  try {
    reminder.value = await ipc.reminderStatus()
    refreshCountdown()
  } catch (e) {
    toastRef.value?.show(String(e))
  }
  tickTimer = window.setInterval(refreshCountdown, 1000)
  unsub = await listen<ReminderStatus>('reminder://state', (e) => {
    reminder.value = e.payload
    refreshCountdown()
  })
})

onUnmounted(() => {
  if (tickTimer) clearInterval(tickTimer)
  unsub?.()
})

function onTray(action: string) {
  if (action === 'open_settings') tab.value = 'settings'
}

const subtitle = computed(() => countdown.value)
</script>

<template>
  <div class="panel">
    <header>
      <div>
        <h1>3D桌宠</h1>
        <p>{{ subtitle }}</p>
      </div>
    </header>
    <nav>
      <button
        v-for="t in tabs"
        :key="t.id"
        :class="{ active: tab === t.id }"
        @click="tab = t.id"
      >
        {{ t.label }}
      </button>
    </nav>
    <main>
      <TaskList v-if="tab === 'todo'" mode="todo" />
      <TaskList v-else-if="tab === 'done'" mode="done" />
      <SettingsForm v-else />
    </main>
    <TrayMenuBridge @action="onTray" />
    <Toast ref="toastRef" />
  </div>
</template>

<style scoped>
.panel {
  height: 100%;
  display: flex;
  flex-direction: column;
  background: var(--bg);
  color: var(--text);
}
header {
  padding: 18px 18px 8px;
}
h1 {
  margin: 0;
  font-size: 20px;
}
header p {
  margin: 6px 0 0;
  color: var(--muted);
  font-size: 12px;
}
nav {
  display: flex;
  gap: 6px;
  padding: 0 14px 10px;
}
nav button {
  flex: 1;
  height: 34px;
  border: none;
  border-radius: 10px;
  background: transparent;
  color: var(--muted);
}
nav button.active {
  background: var(--card);
  color: var(--text);
}
main {
  flex: 1;
  overflow: auto;
  padding: 0 14px 18px;
}
</style>
