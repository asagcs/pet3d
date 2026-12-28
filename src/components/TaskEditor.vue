<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useTasksStore } from '../stores/tasks'
import { taskUpdate } from '../api/ipc'
import type { Recurrence, Task } from '../api/types'

const props = defineProps<{ task?: Task }>()
const emit = defineEmits<{ close: [] }>()
const store = useTasksStore()
const input = ref<HTMLInputElement>()
const title = ref(props.task?.title ?? '')
const priority = ref(props.task?.priority ?? 1)
const due = ref(props.task?.dueAt ?? '')
const rule = ref<Recurrence>(props.task?.recurrence ?? 'none')
const expanded = ref(!!props.task)
const error = ref('')
const saving = ref(false)

function focus() {
  input.value?.focus()
}
defineExpose({ focus })
onMounted(focus)

async function save() {
  const text = title.value.trim()
  if (!text || saving.value) return
  saving.value = true
  error.value = ''
  try {
    const dueAt = due.value || null
    const recurrence = dueAt ? rule.value : 'none'
    if (props.task) {
      await taskUpdate(props.task.id, { title: text, priority: priority.value, dueAt, recurrence })
      emit('close')
    } else {
      await store.create(text, priority.value, dueAt, recurrence)
      title.value = ''
      due.value = ''
      rule.value = 'none'
      expanded.value = false
      focus()
    }
  } catch (e) {
    error.value = String(e)
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <form @submit.prevent="save" @keydown.esc="emit('close')">
    <div class="row">
      <input ref="input" v-model="title" maxlength="120" placeholder="新增待办…" aria-label="待办标题" required />
      <select v-model.number="priority" aria-label="优先级">
        <option :value="0">低</option><option :value="1">中</option><option :value="2">高</option>
      </select>
      <button type="submit" :disabled="saving || !title.trim()">{{ task ? '保存' : '添加' }}</button>
    </div>
    <div v-if="expanded" class="row">
      <input v-model="due" type="datetime-local" aria-label="提醒时间" />
      <select v-model="rule" :disabled="!due" aria-label="重复规则">
        <option value="none">不重复</option><option value="daily">每天</option>
        <option value="weekdays">周一至周五</option><option value="weekly">每周</option>
      </select>
    </div>
    <div class="tools">
      <button v-if="!expanded" type="button" @click="expanded = true">＋ 定时与重复</button>
      <button v-else type="button" @click="due = ''; rule = 'none'">清除时间</button>
      <button v-if="task" type="button" @click="emit('close')">取消</button>
      <span v-else>快速添加 · Ctrl + Shift + F9</span>
    </div>
    <p v-if="error" role="alert">{{ error }}</p>
  </form>
</template>

<style scoped>
form { margin-bottom: 14px; font-size: 12px; }
.row, .tools { display: flex; gap: 6px; align-items: center; margin-top: 7px; }
.tools { justify-content: space-between; color: var(--muted); }
input, select, button {
  height: 36px; border-radius: 9px; border: 1px solid #343743;
  background: #121318; color: var(--text); padding: 0 9px; color-scheme: dark;
}
input { min-width: 0; flex: 1; }
button[type=submit] { background: var(--accent); color: #121318; font-weight: 600; }
button:disabled { opacity: .6; }
.tools button { background: transparent; color: var(--accent); border: none; height: 24px; padding: 0; }
p { color: var(--danger); }
</style>
