import { defineStore } from 'pinia'
import { ref } from 'vue'
import * as ipc from '../api/ipc'
import type { Settings } from '../api/types'

export const useSettingsStore = defineStore('settings', () => {
  const settings = ref<Settings | null>(null)
  const dataDir = ref('')
  const loading = ref(false)
  const error = ref('')

  async function load() {
    loading.value = true
    error.value = ''
    try {
      settings.value = await ipc.settingsGet()
      const paths = await ipc.appPaths()
      dataDir.value = paths.dataDir
    } catch (e) {
      error.value = String(e)
      throw e
    } finally {
      loading.value = false
    }
  }

  async function patch(p: Record<string, unknown>) {
    settings.value = await ipc.settingsSet(p)
    return settings.value
  }

  return { settings, dataDir, loading, error, load, patch }
})
