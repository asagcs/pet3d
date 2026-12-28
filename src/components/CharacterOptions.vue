<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import { listen } from '@tauri-apps/api/event'
import * as ipc from '../api/ipc'
import type { CharacterView, ModelEntry } from '../api/types'

const characters = ref<CharacterView[]>([])
const error = ref('')
const message = ref('')
const busy = ref(false)
const pending = ref<{ path: string; entries: ModelEntry[]; entry: string; relinkId?: string }>()
const trialRef = ref<HTMLElement | null>(null)
const stops: Array<() => void> = []
let disposed = false

async function refresh() {
  characters.value = await ipc.characterList()
}

async function run(action: () => Promise<void>) {
  if (busy.value) return
  busy.value = true
  error.value = ''
  message.value = ''
  try {
    await action()
    await refresh()
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function pick(relinkId?: string) {
  await run(async () => {
    const path = await ipc.characterPickFolder()
    if (!path) return
    const entries = await ipc.characterScan(path)
    pending.value = { path, entries, entry: entries[0]!.relative, relinkId }
  })
}

async function trialLoad(url: string) {
  const host = trialRef.value
  if (!host) throw new Error('预览画布不可用')
  const { Live2DRenderer } = await import('../live2d/Live2DRenderer')
  const { FrameProbe } = await import('../FrameProbe')
  const canvas = document.createElement('canvas')
  canvas.style.width = '100%'
  canvas.style.height = '100%'
  host.appendChild(canvas)
  const renderer = new Live2DRenderer(canvas, new FrameProbe(() => {}))
  try {
    await renderer.load(url)
    if (!await renderer.waitForFrame()) throw new Error('模型没有画出有效画面')
  } finally {
    await renderer.dispose()
    canvas.remove()
  }
}

async function confirmImport() {
  if (!pending.value) return
  const current = pending.value
  await run(async () => {
    if (current.relinkId) {
      await ipc.characterRelink(current.relinkId, current.path, current.entry)
      pending.value = undefined
      message.value = '已重新关联模型'
      return
    }
    const staged = await ipc.characterStage(current.path, current.entry)
    try {
      await trialLoad(staged.modelUrl)
      const created = await ipc.characterCommitImport(staged.token, staged.report.name)
      pending.value = undefined
      message.value = created.missingOptional.length
        ? `已导入。缺少可选资源：${created.missingOptional.join('、')}`
        : '已导入，可切换到该角色'
    } catch (e) {
      await ipc.characterCancel(staged.token)
      throw e
    }
  })
}

async function switchTo(id: string) {
  await run(async () => {
    await ipc.characterSwitch(id)
    message.value = '正在切换角色'
  })
}

async function rename(item: CharacterView) {
  const name = window.prompt('新的昵称', item.name)
  if (!name) return
  await run(async () => { await ipc.characterRename(item.id, name) })
}

async function remove(item: CharacterView) {
  if (!window.confirm(`移除“${item.name}”的受管副本？导入来源、待办和成长记录会保留。`)) return
  await run(async () => { await ipc.characterRemove(item.id) })
}

async function watchEvent(name: string, handler: () => void) {
  const stop = await listen(name, handler)
  if (disposed) stop()
  else stops.push(stop)
}

onMounted(async () => {
  await watchEvent('character://library', () => { void refresh() })
  await watchEvent('character://changed', () => {
    if (message.value === '正在切换角色') message.value = '已切换角色'
    void refresh()
  })
  await watchEvent('character://failed', () => {
    message.value = ''
    error.value = '切换失败，已保留原角色'
    void refresh()
  })
  await refresh()
})
onUnmounted(() => {
  disposed = true
  stops.forEach(stop => stop())
})
</script>

<template>
  <section>
    <h3>角色</h3>
    <p class="hint">同一时间只显示一个角色。导入只复制你有权使用的本地 Live2D 资源，不会执行模型附带脚本。</p>
    <ul>
      <li v-for="item in characters" :key="item.id">
        <strong>{{ item.name }}</strong>
        <span v-if="item.active">当前</span>
        <span v-if="item.needsRelink">需要重新关联</span>
        <button type="button" :disabled="busy || item.active || item.needsRelink" @click="switchTo(item.id)">切换</button>
        <button type="button" :disabled="busy" @click="rename(item)">改名</button>
        <button v-if="item.needsRelink" type="button" :disabled="busy" @click="pick(item.id)">重新关联</button>
        <button v-if="!item.builtin" type="button" :disabled="busy || item.active" @click="remove(item)">移除</button>
      </li>
    </ul>
    <button type="button" :disabled="busy" @click="pick()">导入本地角色</button>
    <button type="button" :disabled="busy" @click="switchTo('builtin-mao')">恢复默认角色</button>
    <div v-if="pending" class="pending">
      <p v-if="pending.entries.length > 1">发现多个模型入口，请选择一个。</p>
      <select v-model="pending.entry">
        <option v-for="entry in pending.entries" :key="entry.relative" :value="entry.relative">{{ entry.relative }}</option>
      </select>
      <button type="button" :disabled="busy" @click="confirmImport">{{ pending.relinkId ? '确认关联' : '预览并导入' }}</button>
      <button type="button" :disabled="busy" @click="pending = undefined">取消</button>
    </div>
    <div ref="trialRef" class="trial" aria-hidden="true" />
    <p v-if="message" class="hint">{{ message }}</p>
    <p v-if="error" class="error">{{ error }}</p>
  </section>
</template>

<style scoped>
section { margin-bottom: 20px; padding: 14px; background: var(--card); border-radius: var(--radius); }
h3 { margin: 0 0 12px; font-size: 14px; }
ul { list-style: none; padding: 0; margin: 0 0 10px; }
li { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; margin-bottom: 8px; font-size: 13px; }
button, select { height: 32px; border-radius: 8px; border: 1px solid #2c2e36; background: #121318; color: var(--text); padding: 0 8px; }
.hint { color: var(--muted); font-size: 12px; line-height: 1.45; }
.error { color: #ff8b8b; font-size: 12px; }
.pending { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 10px; }
.trial { position: fixed; left: 0; top: 0; width: 210px; height: 260px; opacity: 0; pointer-events: none; overflow: hidden; }
</style>
