<script setup lang="ts">
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { useSettingsStore } from '../stores/settings'

const store = useSettingsStore()
const choice = ref<HTMLInputElement>()
const pending = ref<{ raw: string; name: string; tasks: number; logs: number }>()
const busy = ref(false)
const message = ref('')
const error = ref('')

async function run(action: () => Promise<void>) {
  if (busy.value) return
  busy.value = true
  message.value = error.value = ''
  try {
    await action()
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

function selectFile() {
  const file = choice.value?.files?.[0]
  if (!file || !choice.value) return
  choice.value.value = ''
  pending.value = undefined
  void run(async () => {
    const raw = await file.text()
    const data = JSON.parse(raw)
    if (data?.format !== 'pet3d-v1' || !Array.isArray(data.tasks) || !Array.isArray(data.reminders)) {
      throw new Error('请选择桌宠导出的 JSON 备份')
    }
    pending.value = { raw, name: file.name, tasks: data.tasks.length, logs: data.reminders.length }
  })
}

function restore() {
  const file = pending.value
  if (!file) return
  void run(async () => {
    const path = await invoke<string>('backup_restore', { raw: file.raw })
    pending.value = undefined
    message.value = '已恢复。原数据备份在 ' + path
    await store.load()
  })
}

function save() {
  void run(async () => {
    message.value = '已导出到 ' + await invoke<string>('backup_export')
  })
}
</script>

<template>
  <section>
    <h3>备份与恢复</h3>
    <p>备份包含待办、休息记录、亲密度和偏好设置。JSON 文件未加密，请妥善保管。</p>
    <input ref="choice" hidden type="file" accept=".json" @change="selectFile" />
    <fieldset :disabled="busy">
      <button @click="save">导出备份</button>
      <button @click="choice?.click()">从文件恢复</button>
      <button @click="run(() => invoke('backup_folder'))">打开目录</button>
    </fieldset>
    <div v-if="pending">
      <p>{{ pending.name }} · {{ pending.tasks }} 条待办记录 · {{ pending.logs }} 条休息记录</p>
      <p>将覆盖当前数据和偏好，保留本机启动设置和窗口位置。恢复前自动备份。</p>
      <fieldset :disabled="busy">
        <button class="danger" @click="restore">确认覆盖</button>
        <button @click="pending = undefined">取消</button>
      </fieldset>
    </div>
    <p v-if="message" role="status">{{ message }}</p>
    <p v-if="error" role="alert">{{ error }}</p>
  </section>
</template>

<style scoped>
h3 { margin: 0; font-size: 14px; }
p { color: var(--muted); font-size: 12px; line-height: 1.6; overflow-wrap: anywhere; }
fieldset { display: flex; flex-wrap: wrap; gap: 6px; border: 0; margin: 0; padding: 0; }
button { padding: 7px 9px; background: #29343b; color: var(--accent); border: 0; border-radius: 8px; }
.danger, [role=alert] { color: var(--danger); }
[role=status] { color: var(--ok); }
</style>
