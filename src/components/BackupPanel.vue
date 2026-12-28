<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { useSettingsStore } from '../stores/settings'
import { describePreview, describeStatus, formatTime, type BackupPreview, type BackupStatus } from '../assets/backup'

const store = useSettingsStore()
const choice = ref<HTMLInputElement>()
const pending = ref<{ raw: string; name: string; preview: BackupPreview }>()
const status = ref<BackupStatus>()
const snapshot = ref('')
const busy = ref(false)
const message = ref('')
const error = ref('')
const summary = computed(() => status.value && describeStatus(status.value))
const preview = computed(() => pending.value && describePreview(pending.value.preview))
const enabled = computed(() => store.settings?.system.autoBackup ?? true)

let stop: (() => void) | undefined
let disposed = false
onMounted(async () => {
  const unlisten = await listen<BackupStatus>('backup://status', ({ payload }) => { status.value = payload })
  if (disposed) unlisten()
  else stop = unlisten
  try {
    status.value = await invoke<BackupStatus>('backup_status')
  } catch (e) {
    error.value = String(e)
  }
})
onUnmounted(() => {
  disposed = true
  stop?.()
})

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

async function prepare(raw: string, name: string) {
  pending.value = undefined
  pending.value = { raw, name, preview: await invoke<BackupPreview>('backup_preview', { raw }) }
}

function selectFile() {
  const file = choice.value?.files?.[0]
  if (!file || !choice.value) return
  choice.value.value = ''
  void run(async () => {
    if (file.size > 64 * 1024 * 1024) throw new Error('备份文件过大')
    await prepare(await file.text(), file.name)
  })
}

function selectSnapshot() {
  const file = snapshot.value || status.value?.snapshots[0]?.file
  if (!file) return
  void run(async () => prepare(await invoke<string>('backup_read_auto', { file }), file))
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

function saveAs() {
  void run(async () => {
    const path = await invoke<string | null>('backup_save_as')
    if (path) message.value = '已另存到 ' + path
  })
}

function autoNow() {
  void run(async () => {
    status.value = await invoke<BackupStatus>('backup_auto_now')
    snapshot.value = ''
    message.value = '自动备份已完成'
  })
}

function toggle(event: Event) {
  const on = (event.target as HTMLInputElement).checked
  void run(async () => {
    await store.patch({ system: { autoBackup: on } })
    status.value = await invoke<BackupStatus>('backup_status')
  })
}
</script>

<template>
  <section>
    <h3>备份与恢复</h3>
    <p>备份包含待办、休息记录、亲密度、成就、角色配置和偏好设置，不含导入的第三方模型文件。JSON 文件为本地明文，含个人信息，请妥善保管。</p>
    <p>默认保存在数据目录所在的磁盘上，无法防止硬盘损坏。建议定期另存到其他磁盘。</p>
    <input ref="choice" hidden type="file" accept=".json" @change="selectFile" />
    <label class="toggle">
      <input type="checkbox" :checked="enabled" :disabled="busy" @change="toggle" />
      每天自动备份一次，保留最近 {{ status?.keep ?? 7 }} 份
    </label>
    <template v-if="status && summary">
      <p v-if="status.notice" role="alert">{{ status.notice }}</p>
      <p>{{ summary.summary }}</p>
      <p>目录：{{ status.directory }}</p>
      <p v-if="summary.failure" role="alert">{{ summary.failure }}</p>
      <fieldset :disabled="busy">
        <button @click="autoNow">{{ status.error ? '立即重试' : '立即备份' }}</button>
        <template v-if="status.snapshots.length">
          <select v-model="snapshot" aria-label="自动快照">
            <option value="">最新快照</option>
            <option v-for="item in status.snapshots" :key="item.file" :value="item.file">{{ formatTime(item.at) }}</option>
          </select>
          <button @click="selectSnapshot">查看快照</button>
        </template>
      </fieldset>
    </template>
    <fieldset :disabled="busy">
      <button @click="save">导出备份</button>
      <button @click="saveAs">另存为…</button>
      <button @click="choice?.click()">从文件恢复</button>
      <button @click="run(() => invoke('backup_folder'))">打开目录</button>
    </fieldset>
    <div v-if="pending && preview" class="preview">
      <p>{{ pending.name }}</p>
      <p>{{ preview.source }}</p>
      <p>{{ preview.counts }}</p>
      <p v-if="preview.missing" role="alert">{{ preview.missing }}</p>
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
p { color: var(--muted); font-size: 12px; line-height: 1.6; overflow-wrap: anywhere; margin: 6px 0; }
fieldset { display: flex; flex-wrap: wrap; gap: 6px; border: 0; margin: 8px 0 0; padding: 0; }
button, select { padding: 7px 9px; background: #29343b; color: var(--accent); border: 0; border-radius: 8px; }
select { color: var(--text); max-width: 100%; flex: 1; min-width: 0; }
.toggle { display: flex; gap: 6px; align-items: center; font-size: 13px; margin: 10px 0 4px; }
.preview { margin-top: 10px; padding: 8px 10px; border: 1px solid #3a4650; border-radius: 8px; }
.danger, [role=alert] { color: var(--danger); }
[role=status] { color: var(--ok); }
</style>
