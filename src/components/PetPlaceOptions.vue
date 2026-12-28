<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import type { Settings } from '../api/types'
import * as ipc from '../api/ipc'
import { clampOpacity, dodgeHint } from '../petPlace'

const props = defineProps<{ pet: Settings['pet'] }>()
const emit = defineEmits<{ save: [patch: Record<string, unknown>] }>()
const monitors = ref<{ id: string; name: string; primary: boolean }[]>([])
const error = ref('')

const hint = computed(() => dodgeHint(props.pet))

onMounted(async () => {
  try {
    monitors.value = await ipc.petListMonitors()
  } catch (e) {
    error.value = String(e)
  }
})

async function place(monitorId: string | null, reset = false) {
  error.value = ''
  try {
    await ipc.petPlaceOnMonitor(monitorId, reset)
  } catch (e) {
    error.value = String(e)
  }
}
</script>

<template>
  <label class="row">
    <span>透明度 {{ Math.round(clampOpacity(pet.opacity) * 100) }}%</span>
    <input
      type="range"
      min="0.3"
      max="1"
      step="0.05"
      :value="clampOpacity(pet.opacity)"
      @change="emit('save', { pet: { opacity: clampOpacity(Number(($event.target as HTMLInputElement).value)) } })"
    />
  </label>
  <p class="hint">只调整角色画面，气泡、菜单和面板保持清晰。</p>
  <label class="row">
    <span>锁定位置</span>
    <input
      type="checkbox"
      :checked="pet.positionLocked"
      @change="emit('save', { pet: { positionLocked: ($event.target as HTMLInputElement).checked } })"
    />
  </label>
  <p class="hint">锁定后仍可点击、打开菜单和换屏，但不能拖动。</p>
  <label class="row">
    <span>靠近自动让位</span>
    <input
      type="checkbox"
      :disabled="!pet.clickThrough"
      :checked="pet.dodge"
      @change="emit('save', { pet: { dodge: ($event.target as HTMLInputElement).checked } })"
    />
  </label>
  <p class="hint">{{ hint }}</p>
  <label class="row">
    <span>目标显示器</span>
    <select
      :value="pet.position.monitor || ''"
      @change="place(($event.target as HTMLSelectElement).value || null)"
    >
      <option value="">主显示器</option>
      <option v-for="mon in monitors" :key="mon.id" :value="mon.id">
        {{ mon.name }}{{ mon.primary ? '（主屏）' : '' }}
      </option>
    </select>
  </label>
  <div class="actions">
    <button type="button" class="link" @click="place(null)">移至主屏</button>
    <button type="button" class="link" @click="place(null, true)">重置位置</button>
  </div>
  <p v-if="error" class="hint">{{ error }}</p>
</template>

<style scoped>
.row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 10px;
  font-size: 13px;
}
.row input[type='range'] { width: 140px; }
.row select {
  min-width: 88px;
  height: 32px;
  border-radius: 8px;
  border: 1px solid #2c2e36;
  background: #121318;
  color: var(--text);
  padding: 0 8px;
}
.hint {
  color: var(--muted);
  font-size: 12px;
  line-height: 1.45;
  margin: 0 0 10px;
}
.actions { display: flex; gap: 16px; margin-bottom: 10px; }
.link {
  border: none;
  background: transparent;
  color: var(--accent);
  padding: 0;
  font-size: 13px;
}
</style>
