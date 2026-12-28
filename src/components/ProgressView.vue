<script setup lang="ts">
import { computed, ref } from 'vue'
import type { Report } from '../api/progress'
import { friendship } from '../assets/friendship'
import { visibleRewards } from '../assets/achievements'
import AchievementList from './AchievementList.vue'

const props = defineProps<{ report: Report }>()
const bond = computed(() => friendship(props.report.points))
const rewards = computed(() => visibleRewards(props.report.achievements))
const selected = ref('')
const today = computed(() => props.report.days[props.report.days.length - 1]!)
const day = computed(() => props.report.days.find(d => d.date === selected.value) ?? today.value)
const weekdays = ['日', '一', '二', '三', '四', '五', '六']
const headings = computed(() => props.report.days.slice(0, 7).map(d =>
  weekdays[new Date(d.date + 'T12:00').getDay()]))
const metrics = {
  confirmed: '确认休息', tasks: '完成待办', shown: '休息提醒',
  completed: '倒计时结束', snoozed: '推迟', skipped: '跳过',
}
</script>

<template>
  <section class="bond">
    <h2><b>{{ bond.current.name }}<em v-if="rewards.has('badge')" title="起身第一步纪念徽章">★</em><i v-if="rewards.has('title')">规律同行</i></b><span>亲密度 {{ report.points }}</span></h2>
    <progress :value="bond.fraction" max="1" />
    <p v-if="bond.next">再确认 {{ bond.next.points - report.points }} 次休息，解锁「{{ bond.next.name }}」</p>
    <p v-else>所有台词都已解锁，亲密度会继续累计。</p>
    <details v-if="bond.lines.length">
      <summary>已解锁 {{ bond.lines.length }} 句台词</summary>
      <p v-for="line in bond.lines" :key="line">「{{ line }}」</p>
    </details>
  </section>
  <AchievementList v-if="report.achievements?.length" :list="report.achievements" />
  <section>
    <h2>休息日历<span>最近 35 天</span></h2>
    <div class="calendar">
      <small v-for="label in headings" :key="label">{{ label }}</small>
      <button v-for="d in report.days" :key="d.date"
        :title="d.date + ' · 确认休息 ' + d.confirmed + ' 次'"
        :aria-label="d.date + ' 确认休息 ' + d.confirmed + ' 次'"
        :aria-pressed="d.date === day.date"
        :class="{ some: d.confirmed > 0, many: d.confirmed >= 3 }"
        @click="selected = d.date === today.date ? '' : d.date">
        {{ d.date === today.date ? '今' : d.date.slice(8) === '01' ? Number(d.date.slice(5, 7)) + '月' : Number(d.date.slice(8)) }}
      </button>
    </div>
    <p>浅绿表示确认 1–2 次，深绿表示 3 次及以上。</p>
    <h2>{{ day.date }}<span v-if="day.date === today.date">今天</span></h2>
    <div class="metrics">
      <div v-for="(label, key) in metrics" :key="key">
        <strong>{{ day[key] }}</strong>{{ label }}
      </div>
    </div>
    <p>提醒后 30 分钟内，点击面板或右键菜单的“我已休息”即可记录一次。倒计时结束不会自动增加亲密度。</p>
  </section>
</template>

<style scoped>
section { padding: 14px; margin-bottom: 10px; background: var(--card); border-radius: 14px; }
.bond { background: linear-gradient(115deg, #203536, #212c3b); }
h2 { display: flex; justify-content: space-between; align-items: center; margin: 0; font-size: 15px; }
h2 span, p, summary, small, .metrics { color: #adb8c8; font-size: 12px; font-weight: 400; }
p { margin: 8px 0; line-height: 1.6; }
summary { cursor: pointer; color: #94e3cd; }
progress { width: 100%; height: 9px; accent-color: #76d6b5; }
.calendar, .metrics { display: grid; grid-template-columns: repeat(7, 1fr); text-align: center; gap: 5px; margin-top: 10px; }
button { min-width: 0; height: 28px; padding: 0; background: #2a2c34; border: 0; border-radius: 6px; color: var(--text); font-size: 12px; }
button.some { background: #a4dfcc; color: #10362c; }
button.many { background: #236c58; color: white; }
button[aria-pressed=true], button:hover { outline: 2px solid var(--accent); }
.metrics { grid-template-columns: repeat(3, 1fr); row-gap: 10px; }
em { margin-left: 6px; color: #ffd18b; font-style: normal; }
i { margin-left: 8px; padding: 2px 6px; border-radius: 6px; background: #2f5a50; font-size: 11px; font-style: normal; font-weight: 400; }
strong { display: block; font-size: 18px; color: var(--text); }
</style>
