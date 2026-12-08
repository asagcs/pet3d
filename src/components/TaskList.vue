<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { listen } from '@tauri-apps/api/event'
import { useTasksStore } from '../stores/tasks'
import TaskItem from './TaskItem.vue'

const props = defineProps<{ mode: 'todo' | 'done' }>()
const store = useTasksStore()
const draft = ref('')
const priority = ref(1)
const toast = ref('')

const list = computed(() => (props.mode === 'todo' ? store.pending : store.done))

async function load() {
  try {
    await store.refresh(props.mode === 'todo' ? 0 : 1)
  } catch (e) {
    toast.value = String(e)
  }
}

async function add() {
  const t = draft.value.trim()
  if (!t) return
  try {
    await store.create(t, priority.value)
    draft.value = ''
  } catch (e) {
    toast.value = String(e)
  }
}

onMounted(async () => {
  await load()
  await listen('task://changed', () => {
    void load()
  })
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
    <form v-if="mode === 'todo'" class="add" @submit.prevent="add">
      <input v-model="draft" placeholder="新增待办…" maxlength="120" />
      <select v-model.number="priority">
        <option :value="0">低</option>
        <option :value="1">中</option>
        <option :value="2">高</option>
      </select>
      <button type="submit">添加</button>
    </form>
    <p v-if="toast" class="err">{{ toast }}</p>
    <div v-if="!list.length" class="empty">
      {{ mode === 'todo' ? '暂无待办，先加一件小事吧' : '还没有已完成的任务' }}
    </div>
    <div
      v-for="task in list"
      :key="task.id"
      @dragstart="onDragStart(task.id)"
      @dragover.prevent
      @drop="onDrop(task.id)"
    >
      <TaskItem
        :task="task"
        :mode="mode"
        @toggle="store.complete"
        @remove="store.remove"
        @restore="store.reopen"
      />
    </div>
  </div>
</template>

<style scoped>
.add {
  display: grid;
  grid-template-columns: 1fr 64px 64px;
  gap: 8px;
  margin-bottom: 14px;
}
.add input,
.add select,
.add button {
  height: 36px;
  border-radius: 10px;
  border: 1px solid #2c2e36;
  background: #121318;
  color: var(--text);
  padding: 0 10px;
}
.add button {
  background: var(--accent);
  color: #111;
  border: none;
  font-weight: 600;
}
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
