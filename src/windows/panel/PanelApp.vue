<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, ref } from 'vue'
import { listen } from '@tauri-apps/api/event'
import { useSettingsStore } from '../../stores/settings'
import type { Settings } from '../../api/types'
import ProgressView from '../../components/ProgressView.vue'
import { useProgress } from '../../composables/useProgress'
import ReminderBar from '../../components/ReminderBar.vue'
import TaskList from '../../components/TaskList.vue'
import SettingsForm from '../../components/SettingsForm.vue'
import TrayMenuBridge from '../../components/TrayMenuBridge.vue'
import Toast from '../../components/Toast.vue'
const tasks = ref<InstanceType<typeof TaskList>>()
const tab = ref<'today' | 'todo' | 'done' | 'progress' | 'settings'>(
  new URLSearchParams(location.search).get('tab') === 'settings' ? 'settings' : 'todo',
)
const toastRef = ref<InstanceType<typeof Toast> | null>(null)
const { report, saving, confirmBreak } = useProgress(text => toastRef.value?.show(text))
const tabs = [
  { id: 'todo' as const, label: '待办' },
  { id: 'today' as const, label: '今日' },
  { id: 'done' as const, label: '已完成' },
  { id: 'progress' as const, label: '成长' },
  { id: 'settings' as const, label: '设置' },
]

const settingsStore = useSettingsStore()
let stopSettings: (() => void) | undefined
let disposed = false
onMounted(async () => {
  const stop = await listen<Settings>('settings://changed', ({ payload }) => {
    settingsStore.settings = payload
  })
  if (disposed) stop()
  else stopSettings = stop
})
onUnmounted(() => {
  disposed = true
  stopSettings?.()
})

function onTray(action: string) {
  if (action === 'quick_add') {
    tab.value = 'todo'
    void nextTick(() => tasks.value?.focus())
  }
  if (action === 'open_settings') tab.value = 'settings'
}

</script>

<template>
  <div class="panel">
    <header>
      <div>
        <h1>桌宠
          <button v-if="report?.pendingId" :disabled="saving" @click="confirmBreak">我已休息</button>
        </h1>
        <ReminderBar @error="toastRef?.show($event)" />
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
      <template v-if="tab === 'progress'">
        <ProgressView v-if="report" :report="report" />
        <p v-else>正在读取休息记录…</p>
      </template>
      <TaskList v-else-if="tab !== 'settings'" ref="tasks" :key="tab" :mode="tab" />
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
h1 button {
  float: right;
  border: none;
  border-radius: 8px;
  background: #94e3cd;
  color: #123830;
  padding: 5px 12px;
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
  box-shadow: inset 0 -2px var(--accent);
  background: var(--card);
  color: var(--text);
}
main {
  flex: 1;
  overflow: auto;
  padding: 0 14px 18px;
}
</style>
