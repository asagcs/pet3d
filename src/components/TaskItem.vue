<script setup lang="ts">
import { computed } from 'vue'
import type { Task } from '../api/types'

const props = defineProps<{ task: Task; now: Date; mode: 'todo' | 'done' }>()
const emit = defineEmits<{
  edit: []
  toggle: [id: number]
  remove: [id: number]
  restore: [id: number]
}>()

const priorityClass = computed(() => ['low', 'mid', 'high'][props.task.priority] ?? 'mid')
const repeat = { none: '', daily: ' · 每天', weekly: ' · 每周', weekdays: ' · 周一至周五' }
const overdue = computed(() => props.task.dueAt && new Date(props.task.dueAt) < props.now)

function formatTime(iso: string | null) {
  if (!iso) return ''
  try {
    const d = new Date(iso)
    return d.toLocaleString('zh-CN', {
      month: '2-digit',
      day: '2-digit',
      hour: '2-digit',
      minute: '2-digit',
    })
  } catch {
    return ''
  }
}
</script>

<template>
  <div class="item" :class="priorityClass" draggable="true">
    <button
      v-if="mode === 'todo'"
      class="check"
      title="完成"
      @click="emit('toggle', task.id)"
    />
    <button
      v-else
      class="check done"
      title="恢复为待办"
      @click="emit('restore', task.id)"
    >
      ✓
    </button>
    <div class="body">
      <div class="title">{{ task.title }}</div>
      <div v-if="mode === 'todo' && task.dueAt" class="meta" :class="{ overdue }">
        {{ overdue ? '已到期 · ' : '' }}{{ formatTime(task.dueAt) }}{{ repeat[task.recurrence] }}
      </div>
      <div v-if="mode === 'done' && task.completedAt" class="meta">
        完成于 {{ formatTime(task.completedAt) }}
      </div>
    </div>
    <button v-if="mode === 'todo'" class="edit" @click="emit('edit')">编辑</button>
    <button class="del" title="删除" @click="emit('remove', task.id)">×</button>
  </div>
</template>

<style scoped>
.item {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 10px 12px;
  background: var(--card);
  border-radius: 12px;
  border-left: 3px solid var(--priority-mid);
  margin-bottom: 8px;
}
.item.low {
  border-left-color: var(--priority-low);
}
.item.mid {
  border-left-color: var(--priority-mid);
}
.item.high {
  border-left-color: var(--priority-high);
}
.check {
  width: 18px;
  height: 18px;
  margin-top: 2px;
  border-radius: 5px;
  border: 1.5px solid var(--muted);
  background: transparent;
  color: var(--ok);
  flex-shrink: 0;
  padding: 0;
  line-height: 1;
}
.check.done {
  border-color: var(--ok);
  background: rgba(109, 206, 162, 0.15);
  font-size: 12px;
}
.body {
  flex: 1;
  min-width: 0;
}
.title {
  font-size: 14px;
  word-break: break-word;
}
.meta {
  margin-top: 4px;
  font-size: 12px;
  color: var(--muted);
}
.edit { color: var(--accent); font-size: 12px; background: transparent; border: 0; }
.overdue { color: var(--danger); }
.del {
  border: none;
  background: transparent;
  color: var(--muted);
  font-size: 18px;
  line-height: 1;
  padding: 0 4px;
}
.del:hover {
  color: var(--danger);
}
</style>
