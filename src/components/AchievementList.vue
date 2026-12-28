<script setup lang="ts">
import { ref } from 'vue'
import { achievementSetEnabled } from '../api/progress'
import { copyOf, type Achievement } from '../assets/achievements'

defineProps<{ list: Achievement[] }>()
const error = ref('')

async function toggle(item: Achievement, enabled: boolean) {
  error.value = ''
  try {
    await achievementSetEnabled(item.id, enabled)
  } catch (e) {
    error.value = String(e)
  }
}
</script>

<template>
  <section>
    <h2>成就<span>{{ list.filter(a => a.unlockedAt).length }} / {{ list.length }}</span></h2>
    <article v-for="item in list" :key="item.id" :class="{ locked: !item.unlockedAt }">
      <header>
        <strong>{{ copyOf(item.id).title }}</strong>
        <small>{{ item.unlockedAt ? '已解锁' : `${item.current} / ${item.target}` }}</small>
      </header>
      <p>{{ copyOf(item.id).description }} · 奖励：{{ copyOf(item.id).reward }}</p>
      <label v-if="item.unlockedAt">
        <input type="checkbox" :checked="item.enabled"
          @change="toggle(item, ($event.target as HTMLInputElement).checked)" />
        启用奖励
      </label>
      <progress v-else :value="item.current" :max="item.target" />
    </article>
    <p v-if="error" role="alert">{{ error }}</p>
    <p>成就按你确认的休息记录计算，切换角色不会改变。</p>
  </section>
</template>

<style scoped>
section { padding: 14px; margin-bottom: 10px; background: var(--card); border-radius: 14px; }
h2, header { display: flex; justify-content: space-between; align-items: center; margin: 0; }
h2 { font-size: 15px; }
h2 span, p, small, label { color: #adb8c8; font-size: 12px; font-weight: 400; }
article { margin-top: 10px; padding: 10px; border-radius: 10px; background: #202a33; }
article.locked { opacity: .7; }
strong { font-size: 13px; }
p { margin: 6px 0; line-height: 1.5; }
label { display: flex; gap: 6px; align-items: center; }
progress { width: 100%; height: 6px; accent-color: #76d6b5; }
[role=alert] { color: var(--danger); }
</style>
