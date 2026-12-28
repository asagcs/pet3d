<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { listen } from '@tauri-apps/api/event'
import { useTasksStore } from '../stores/tasks'
import TaskItem from './TaskItem.vue'
import TaskEditor from './TaskEditor.vue'

const props = defineProps<{ mode: 'todo' | 'done' | 'today' }>()
const store = useTasksStore()
const editor = ref<InstanceType<typeof TaskEditor>>()
const editing = ref<number>()
const toast = ref('')
const now = ref(new Date())
const clock = window.setInterval(() => { now.value = new Date() }, 15000)
let disposed = false
let unsubscribe: (() => void) | undefined

defineExpose({ focus: () => editor.value?.focus() })

const list = computed(() => {
  if (props.mode === 'done') return store.done
  if (props.mode === 'todo') return store.pending
  const tomorrow = new Date(now.value)
  tomorrow.setHours(24, 0, 0, 0)
  return store.pending.filter(task => task.dueAt && new Date(task.dueAt) < tomorrow)
    .sort((a, b) => a.dueAt!.localeCompare(b.dueAt!))
})

async function run(action: () => Promise<void>) {
  toast.value = ''
  try {
    await action()
  } catch (e) {
    toast.value = String(e)
  }
}

onMounted(async () => {
  const refresh = () => run(() => store.refresh())
  unsubscribe = await listen('task://changed', refresh)
  if (disposed) return unsubscribe()
  await refresh()
})
onUnmounted(() => {
  disposed = true
  clearInterval(clock)
  unsubscribe?.()
})

let dragId: number | null = null
function onDragStart(id: number) {
  dragId = id
}
async function onDrop(targetId: number) {
  if (props.mode !== 'todo' || dragId == null || dragId === targetId) return
  const ids = list.value.map((t) => t.id)
  const from = ids.indexOf(dragId)
  const to = ids.indexOf(targetId)
  if (from < 0 || to < 0) return
  ids.splice(from, 1)
  ids.splice(to, 0, dragId)
  try {
    await store.reorder(ids)
  } catch (e) {
    toast.value = String(e)
  }
  dragId = null
}
</script>

<template>
  <div class="list">
    <TaskEditor v-if="mode === 'todo'" ref="editor" />
    <p v-if="mode === 'today'" class="hint">包含今天到期和已逾期的待办，按提醒时间排列。</p>
    <p v-if="toast" class="err">{{ toast }}</p>
    <div v-if="!list.length" class="empty">
      {{ mode === 'today' ? '今天没有到期的待办' : mode === 'todo' ? '暂无待办，先加一件小事吧' : '还没有已完成的任务' }}
    </div>
    <div
      v-for="task in list"
      :key="task.id"
      @dragstart="onDragStart(task.id)"
      @dragover.prevent
      @drop="onDrop(task.id)"
    >
      <TaskEditor v-if="editing === task.id" :task="task" @close="editing = undefined" />
      <TaskItem v-else
        :task="task"
        :mode="mode === 'done' ? 'done' : 'todo'"
        :now="now"
        @edit="editing = task.id"
        @toggle="run(() => store.complete(task.id))"
        @remove="run(() => store.remove(task.id))"
        @restore="run(() => store.reopen(task.id))"
      />
    </div>
  </div>
</template>

<style scoped>
.hint { color: var(--muted); font-size: 12px; }
.empty {
  color: var(--muted);
  text-align: center;
  padding: 32px 8px;
  font-size: 13px;
}
.err {
  color: var(--danger);
  font-size: 12px;
}
</style>
