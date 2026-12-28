import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import * as ipc from '../api/ipc'
import type { Task, Recurrence } from '../api/types'

export const useTasksStore = defineStore('tasks', () => {
  const items = ref<Task[]>([])
  const error = ref('')

  const pending = computed(() => items.value.filter((t) => t.status === 0))
  const done = computed(() => items.value.filter((t) => t.status === 1))

  async function refresh(status?: number) {
    error.value = ''
    try {
      items.value = await ipc.taskList({ status })
    } catch (e) {
      error.value = String(e)
      throw e
    }
  }

  async function create(title: string, priority: number, dueAt: string | null, recurrence: Recurrence) {
    await ipc.taskCreate(title, '', priority, dueAt, recurrence)
    await refresh(0)
  }

  async function complete(id: number) {
    await ipc.taskSetStatus(id, 1)
    await refresh()
  }

  async function reopen(id: number) {
    await ipc.taskSetStatus(id, 0)
    await refresh()
  }

  async function remove(id: number) {
    await ipc.taskDelete(id)
    await refresh()
  }

  async function restore(id: number) {
    await ipc.taskRestore(id)
    await refresh()
  }

  async function reorder(ids: number[]) {
    await ipc.taskReorder(ids)
    await refresh(0)
  }

  return {
    items,
    pending,
    done,
    error,
    refresh,
    create,
    complete,
    reopen,
    remove,
    restore,
    reorder,
  }
})
