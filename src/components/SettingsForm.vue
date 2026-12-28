<script setup lang="ts">
import ChatOptions from './ChatOptions.vue'
import WorkHoursOptions from './WorkHoursOptions.vue'
import PetPlaceOptions from './PetPlaceOptions.vue'
import BackupPanel from './BackupPanel.vue'
import CharacterOptions from './CharacterOptions.vue'
import { computed, onMounted, ref } from 'vue'
import { useSettingsStore } from '../stores/settings'
import * as ipc from '../api/ipc'
import { previewLine } from '../assets/dialogue'
import { resolvePersonality } from '../assets/mood'

const store = useSettingsStore()
const msg = ref('')
const autostartOk = ref<boolean | null>(null)

const s = computed(() => store.settings)
const personality = computed(() => resolvePersonality(s.value?.pet.personality, s.value?.pet.flirtyDialogue ?? true))
const personalityHint = computed(() => ({
  flirty: '语气更亲昵，适合想被陪伴的时候。',
  daily: '轻松日常，不带撩人语气。',
  gentle: '温柔慢节奏，先照顾情绪再提醒。',
  proud: '嘴硬心软，会督促你起来活动。',
}[personality.value]))
const personalityPreview = computed(() => previewLine(personality.value, personality.value === 'flirty', 'click'))

onMounted(async () => {
  await store.load()
  try {
    autostartOk.value = await ipc.autostartGet()
  } catch {
    autostartOk.value = null
  }
})

async function save(patch: Record<string, unknown>) {
  msg.value = ''
  try {
    await store.patch(patch)
    msg.value = '已保存'
    if (patch.system && typeof (patch.system as { autoStart?: boolean }).autoStart === 'boolean') {
      autostartOk.value = (patch.system as { autoStart: boolean }).autoStart
    }
  } catch (e) {
    msg.value = String(e)
  }
}

async function resetReminder() {
  await ipc.reminderReset()
  msg.value = '计时已重置'
}
</script>

<template>
  <div v-if="s" class="form">
    <section>
      <h3>提醒</h3>
      <label class="row">
        <span>久坐提醒 · {{ s.reminder.enabled ? '已开启' : '已关闭' }}</span>
        <input
          type="checkbox"
          :checked="s.reminder.enabled"
          @change="save({ reminder: { enabled: ($event.target as HTMLInputElement).checked } })"
        />
      </label>
      <label class="row">
        <span>间隔（分钟）</span>
        <input
          type="number"
          min="5"
          max="180"
          :value="s.reminder.intervalMinutes"
          @change="save({ reminder: { intervalMinutes: Number(($event.target as HTMLInputElement).value) } })"
        />
      </label>
      <label class="row">
        <span>遮罩时长（秒）</span>
        <input
          type="number"
          min="10"
          max="600"
          :value="s.reminder.durationSeconds"
          @change="save({ reminder: { durationSeconds: Number(($event.target as HTMLInputElement).value) } })"
        />
      </label>
      <label class="row">
        <span>提示音</span>
        <input
          type="checkbox"
          :checked="s.reminder.sound"
          @change="save({ reminder: { sound: ($event.target as HTMLInputElement).checked } })"
        />
      </label>
      <label class="row">
        <span>系统通知</span>
        <input
          type="checkbox"
          :checked="s.reminder.systemNotify"
          @change="save({ reminder: { systemNotify: ($event.target as HTMLInputElement).checked } })"
        />
      </label>
      <label class="row">
        <span>离席 5 分钟后重新计时</span>
        <input type="checkbox" :checked="s.reminder.detectIdle"
          @change="save({ reminder: { detectIdle: ($event.target as HTMLInputElement).checked } })" />
      </label>
      <p class="hint">按键鼠空闲时间判断，回来后从头计时。阅读或看视频时也可能触发。</p>
      <label class="row">
        <span>全屏时免打扰</span>
        <input type="checkbox" :checked="s.reminder.quietFullscreen"
          @change="save({ reminder: { quietFullscreen: ($event.target as HTMLInputElement).checked } })" />
      </label>
      <label class="row">
        <span>桌宠提前 2 分钟预告</span>
        <input type="checkbox" :checked="s.reminder.advanceNotice"
          @change="save({ reminder: { advanceNotice: ($event.target as HTMLInputElement).checked } })" />
      </label>
      <label class="row">
        <span>到点后 3 分钟再轻提示一次</span>
        <input type="checkbox" :checked="s.reminder.followUpNotice"
          @change="save({ reminder: { followUpNotice: ($event.target as HTMLInputElement).checked } })" />
      </label>
      <WorkHoursOptions :work-hours="s.reminder.workHours" @save="save" />
      <button class="link" type="button" @click="resetReminder">重置计时</button>
    </section>

    <section>
      <h3>强制休息遮罩</h3>
      <p class="hint">
        可拦截鼠标与普通窗口切换；无法拦截 Ctrl+Alt+Del、Win 键、任务管理器等系统热键。真正锁屏请用 Win+L。
      </p>
      <label class="row">
        <span>提醒时开启遮罩</span>
        <input
          type="checkbox"
          :checked="s.lock.maskOnRemind"
          @change="save({ lock: { maskOnRemind: ($event.target as HTMLInputElement).checked } })"
        />
      </label>
      <label class="row">
        <span>长按 3 秒跳过</span>
        <input
          type="checkbox"
          :checked="s.lock.requireHoldToSkip"
          @change="save({ lock: { requireHoldToSkip: ($event.target as HTMLInputElement).checked } })"
        />
      </label>
      <label class="row">
        <span>覆盖所有显示器</span>
        <input
          type="checkbox"
          :checked="s.lock.maskAllDisplays"
          @change="save({ lock: { maskAllDisplays: ($event.target as HTMLInputElement).checked } })"
        />
      </label>
    </section>

    <CharacterOptions />

    <section>
      <h3>桌宠</h3>
      <label class="row">
        <span>缩放 {{ s.pet.scale.toFixed(2) }}</span>
        <input
          type="range"
          min="0.6"
          max="1.6"
          step="0.05"
          :value="s.pet.scale"
          @change="save({ pet: { scale: Number(($event.target as HTMLInputElement).value) } })"
        />
      </label>
      <label class="row">
        <span>始终置顶</span>
        <input type="checkbox" :checked="s.pet.alwaysOnTop"
          @change="save({ pet: { alwaysOnTop: ($event.target as HTMLInputElement).checked } })" />
      </label>
      <label class="row">
        <span>点击穿透</span>
        <input
          type="checkbox"
          :checked="s.pet.clickThrough"
          @change="save({ pet: { clickThrough: ($event.target as HTMLInputElement).checked } })"
        />
      </label>
      <label class="row">
        <span>相框模式（透明发黑兜底）</span>
        <input
          type="checkbox"
          :checked="s.pet.frameMode"
          @change="save({ pet: { frameMode: ($event.target as HTMLInputElement).checked } })"
        />
      </label>
      <label class="row">
        <span>气泡</span>
        <input
          type="checkbox"
          :checked="s.pet.bubbleEnabled"
          @change="save({ pet: { bubbleEnabled: ($event.target as HTMLInputElement).checked } })"
        />
      </label>
      <label class="row">
        <span>主动搭话与早晚问候</span>
        <input type="checkbox" :disabled="!s.pet.bubbleEnabled" :checked="s.pet.smallTalk"
          @change="save({ pet: { smallTalk: ($event.target as HTMLInputElement).checked } })" />
      </label>
      <ChatOptions v-if="s.pet.bubbleEnabled && s.pet.smallTalk" :chat="s.pet.chat"
        @change="chat => save({ pet: { chat } })" />
      <p class="hint">搭话设置不影响点击互动、久坐和待办提醒。</p>
      <label class="row">
        <span>悬停快捷菜单</span>
        <input type="checkbox" :checked="s.pet.hoverMenu"
          @change="save({ pet: { hoverMenu: ($event.target as HTMLInputElement).checked } })" />
      </label>
      <PetPlaceOptions :pet="s.pet" @save="save" />
      <label class="row">
        <span>桌宠性格</span>
        <select :value="s.pet.personality || (s.pet.flirtyDialogue ? 'flirty' : 'daily')"
          @change="save({ pet: { personality: ($event.target as HTMLSelectElement).value, flirtyDialogue: ($event.target as HTMLSelectElement).value === 'flirty' } })">
          <option value="flirty">微醺撩人</option>
          <option value="daily">日常陪伴</option>
          <option value="proud">傲娇督促</option>
          <option value="gentle">温柔治愈</option>
        </select>
      </label>
      <p class="hint">{{ personalityHint }} 预览：{{ personalityPreview }}</p>
      <p class="hint">每隔约一秒点一下桌宠，第 3 次和第 5 次有特别回应。双击仍可打开面板。预览不会改变当前心情。</p>
      <label class="row">
        <span>帧率上限</span>
        <select
          :value="s.pet.maxFps"
          @change="save({ pet: { maxFps: Number(($event.target as HTMLSelectElement).value) } })"
        >
          <option :value="30">30</option>
          <option :value="60">60</option>
        </select>
      </label>
    </section>

    <section>
      <h3>系统</h3>
      <label class="row">
        <span>开机自启</span>
        <input
          type="checkbox"
          :checked="s.system.autoStart"
          @change="save({ system: { autoStart: ($event.target as HTMLInputElement).checked } })"
        />
      </label>
      <p class="hint">
        自启状态：
        <template v-if="autostartOk === true">已在系统启动项中注册</template>
        <template v-else-if="autostartOk === false">已移除</template>
        <template v-else>未知</template>
      </p>
      <label class="row">
        <span>自启后仅托盘</span>
        <input
          type="checkbox"
          :checked="s.system.startMinimized"
          @change="save({ system: { startMinimized: ($event.target as HTMLInputElement).checked } })"
        />
      </label>
      <p class="path">数据目录：{{ store.dataDir || '…' }}</p>
    </section>

    <BackupPanel />
    <p v-if="msg" class="msg">{{ msg }}</p>
  </div>
</template>

<style scoped>
.form section {
  margin-bottom: 20px;
  padding: 14px;
  background: var(--card);
  border-radius: var(--radius);
}
h3 {
  margin: 0 0 12px;
  font-size: 14px;
  font-weight: 600;
}
.row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 10px;
  font-size: 13px;
}
.row input[type='number'],
.row select {
  min-width: 88px;
  height: 32px;
  border-radius: 8px;
  border: 1px solid #2c2e36;
  background: #121318;
  color: var(--text);
  padding: 0 8px;
}
.row input[type='range'] {
  width: 140px;
}
.hint {
  color: var(--muted);
  font-size: 12px;
  line-height: 1.45;
  margin: 0 0 10px;
}
.path {
  font-size: 12px;
  color: var(--muted);
  word-break: break-all;
  margin: 8px 0 0;
}
.link {
  border: none;
  background: transparent;
  color: var(--accent);
  padding: 0;
  font-size: 13px;
}
.msg {
  color: var(--ok);
  font-size: 13px;
}
</style>
