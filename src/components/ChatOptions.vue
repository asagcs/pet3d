<script setup lang="ts">
import { computed } from 'vue'
import type { ChatSettings } from '../api/types'

const props = defineProps<{ chat: ChatSettings }>()
const emit = defineEmits<{ change: [patch: Partial<ChatSettings>] }>()
const hours = Array.from({ length: 24 }, (_, h) => h)
const label = (h: number) => String(h).padStart(2, '0') + ':00'
const windowText = computed(() => {
  const { start, end } = props.chat
  return start === end ? '全天可搭话' : label(start) + ' 至 ' + (end < start ? '次日 ' : '') + label(end)
})
function update(key: 'start' | 'end' | 'interval', event: Event) {
  const value = Number((event.target as HTMLSelectElement).value)
  if (key === 'interval') {
    emit('change', value ? { greetingsOnly: false, interval: value } : { greetingsOnly: true })
  } else {
    emit('change', { [key]: value })
  }
}
</script>

<template>
  <section aria-label="主动搭话设置">
    <label>搭话频率
      <select :value="chat.greetingsOnly ? 0 : chat.interval"
        @change="update('interval', $event)">
        <option v-for="n in [10, 20, 30, 60, 120]" :key="n" :value="n">至少间隔 {{ n }} 分钟</option>
        <option :value="0">仅早晚问候</option>
      </select>
    </label>
    <div>搭话时段
      <span>
        <select aria-label="开始时间" :value="chat.start" @change="update('start', $event)">
          <option v-for="h in hours" :key="h" :value="h">{{ label(h) }}</option>
        </select>
        至
        <select aria-label="结束时间" :value="chat.end" @change="update('end', $event)">
          <option v-for="h in hours" :key="h" :value="h">{{ label(h) }}</option>
        </select>
      </span>
    </div>
    <small>{{ windowText }}，起止相同表示全天。</small>
    <small v-if="chat.greetingsOnly">仅在所选时段与早上 06:00–11:00、晚上 18:00–23:00 重叠时问候，每段最多一次。</small>
  </section>
</template>

<style scoped>
section { padding: 10px; margin-bottom: 8px; background: #121a20; border-radius: 10px; }
label, div { display: flex; justify-content: space-between; align-items: center; font-size: 13px; margin-bottom: 8px; }
select { color: var(--text); background: #223038; border: 1px solid #39474f; border-radius: 7px; padding: 5px; }
small { display: block; color: var(--muted); line-height: 1.6; font-size: 12px; }
</style>
