<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import type { WorkHours } from '../api/types'
import * as ipc from '../api/ipc'

const props = defineProps<{ workHours: WorkHours }>()
const emit = defineEmits<{ save: [patch: Record<string, unknown>] }>()
const draft = ref<WorkHours>(clone(props.workHours))
const preview = ref('')
const error = ref('')
const days = [
  { id: 1, label: '一' }, { id: 2, label: '二' }, { id: 3, label: '三' },
  { id: 4, label: '四' }, { id: 5, label: '五' }, { id: 6, label: '六' }, { id: 7, label: '日' },
]

function clone(value: WorkHours): WorkHours {
  return JSON.parse(JSON.stringify(value))
}

watch(() => props.workHours, value => { draft.value = clone(value) }, { deep: true })

const summary = computed(() => preview.value || error.value)

async function refresh() {
  error.value = ''
  preview.value = ''
  try {
    const result = await ipc.workHoursPreview(draft.value)
    if (!result.ok) {
      error.value = result.error || '工作时间无效'
      return
    }
    const work = result.nextWorkStart ? format(result.nextWorkStart) : '暂无'
    const lunch = result.nextLunchStart && result.nextLunchEnd
      ? `${format(result.nextLunchStart)}–${format(result.nextLunchEnd)}`
      : '未安排'
    preview.value = `下次上班 ${work} · 下次午休 ${lunch}`
  } catch (e) {
    error.value = String(e)
  }
}

function format(stamp: number) {
  return new Date(stamp * 1000).toLocaleString('zh-CN', {
    month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit', hourCycle: 'h23',
  })
}

function toggleDay(id: number) {
  const next = new Set(draft.value.days)
  if (next.has(id)) next.delete(id)
  else next.add(id)
  draft.value.days = [...next].sort((a, b) => a - b)
  void refresh()
}

async function save() {
  await refresh()
  if (error.value) return
  emit('save', { reminder: { workHours: draft.value } })
}

watch(draft, () => { void refresh() }, { deep: true, immediate: true })
</script>

<template>
  <section aria-label="工作时间">
    <label class="row">
      <span>仅在工作时间提醒久坐</span>
      <input type="checkbox" :checked="draft.enabled" @change="draft.enabled = ($event.target as HTMLInputElement).checked" />
    </label>
    <div class="days">
      <button v-for="day in days" :key="day.id" type="button" :class="{ on: draft.days.includes(day.id) }"
        @click="toggleDay(day.id)">{{ day.label }}</button>
    </div>
    <label class="row"><span>上班</span><input type="time" v-model="draft.start" /></label>
    <label class="row"><span>下班</span><input type="time" v-model="draft.end" /></label>
    <label class="row">
      <span>午休</span>
      <input type="checkbox" :checked="draft.lunch.enabled"
        @change="draft.lunch.enabled = ($event.target as HTMLInputElement).checked" />
    </label>
    <label class="row"><span>午休开始</span><input type="time" v-model="draft.lunch.start" /></label>
    <label class="row"><span>午休结束</span><input type="time" v-model="draft.lunch.end" /></label>
    <p class="hint">{{ summary || '保存前会显示下一次上班和午休。定时待办不受工作时间限制。' }}</p>
    <button type="button" class="link" @click="save">保存工作时间</button>
  </section>
</template>

<style scoped>
section { padding: 10px; margin: 8px 0 12px; background: #121a20; border-radius: 10px; }
.row { display: flex; justify-content: space-between; align-items: center; font-size: 13px; margin-bottom: 8px; }
.days { display: flex; gap: 6px; margin-bottom: 8px; }
.days button { border: 0; border-radius: 7px; padding: 4px 8px; background: #223038; color: var(--text); }
.days button.on { background: #80e0c4; color: #102c2b; }
input[type='time'] { background: #121318; color: var(--text); border: 1px solid #2c2e36; border-radius: 8px; height: 32px; }
.hint { color: var(--muted); font-size: 12px; line-height: 1.45; margin: 0 0 8px; }
.link { border: none; background: transparent; color: var(--accent); padding: 0; font-size: 13px; }
</style>
