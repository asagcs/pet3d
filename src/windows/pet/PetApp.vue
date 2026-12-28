<script setup lang="ts">
import { reminderDisplay } from '../../reminderDisplay'
import { FrameProbe } from '../../FrameProbe'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { Menu } from '@tauri-apps/api/menu'
import { listen } from '@tauri-apps/api/event'
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { storeToRefs } from 'pinia'
import PetQuickMenu from '../../components/PetQuickMenu.vue'
import { useHoverMenu } from '../../composables/useHoverMenu'
import { usePetMood } from '../../composables/usePetMood'
import Bubble from '../../components/Bubble.vue'
import TrayMenuBridge from '../../components/TrayMenuBridge.vue'
import * as ipc from '../../api/ipc'
import type { CharacterView, Settings } from '../../api/types'
import { availableActions, BUILTIN_CHARACTER, createSwitchGate } from '../../live2d/character'
import { chatStorage, createChatClock, createTaps } from '../../assets/companion'
import { createDialogue } from '../../assets/dialogue'
import { rewardGreetings } from '../../assets/achievements'
import { resolvePersonality } from '../../assets/mood'
import { useClickThrough } from '../../composables/useClickThrough'
import { usePetDrag } from '../../composables/usePetDrag'
import { usePetFriendship } from '../../composables/usePetFriendship'
import { usePetRoutine } from '../../composables/usePetRoutine'
import { clickReaction } from '../../live2d/reactions'
import type { Live2DRenderer } from '../../live2d/Live2DRenderer'
import { usePetStore } from '../../stores/pet'
import { useSettingsStore } from '../../stores/settings'
const BASE_2D = { width: 210, height: 260 }

const canvasRef = ref<HTMLCanvasElement | null>(null)
const settingsStore = useSettingsStore()
const petStore = usePetStore()
const loadFailed = ref(false)
const width = ref(BASE_2D.width)
const height = ref(BASE_2D.height)
const scale = ref(1)
const frameMode = ref(false)
const clickThrough = ref(true)
const bubbleEnabled = ref(true)
const maxFps = ref(60)
const opacity = ref(1)
const positionLocked = ref(false)

const probe = new FrameProbe(() => { void ipc.frameOk() })
let renderGeneration = 0
let renderer2d: Live2DRenderer | null = null
let unsubs: Array<() => void> = []
const switchGate = createSwitchGate()
let activeCharacter: CharacterView = BUILTIN_CHARACTER

// Short windows have too little space above the eyes for a wrapped line.
const flipBubble = computed(() => height.value < 230)

function playMotion(name: string) {
  renderer2d?.play(name)
}

function setVisualOffsetX(x: number) {
  renderer2d?.setVisualOffsetX(x)
}

function resizeRenderer() {
  renderer2d?.resize()
}

const canvasKey = ref(0)
let mounting: Promise<unknown> = Promise.resolve()

function mountRenderer(character: CharacterView = activeCharacter) {
  const run = mounting.then(() => mountNow(character))
  mounting = run.catch(() => false)
  return run
}

async function mountNow(character: CharacterView) {
  const generation = renderGeneration
  if (renderer2d) {
    try {
      await renderer2d.replace(character.modelUrl, character)
    } catch (err) {
      console.error('Live2D 切换失败', err)
      return false
    }
    if (generation !== renderGeneration) return false
    activeCharacter = character
    probe.request()
    return true
  }
  loadFailed.value = false
  await nextTick()
  const canvas = canvasRef.value
  if (!canvas) return false
  try {
    const { Live2DRenderer } = await import('../../live2d/Live2DRenderer')
    if (generation !== renderGeneration) return false
    renderer2d = new Live2DRenderer(canvas, probe)
    renderer2d.setMaxFps(maxFps.value)
    renderer2d.setVisible(visible)
    await renderer2d.load(character.modelUrl, character)
    if (generation !== renderGeneration) return false
    activeCharacter = character
    probe.request()
    return true
  } catch (err) {
    if (generation !== renderGeneration) return false
    console.error('Live2D 加载失败', err)
    await renderer2d?.dispose()
    renderer2d = null
    // A disposed WebGL context cannot be reused on the same canvas.
    canvasKey.value++
    loadFailed.value = true
    return false
  }
}

let committed: CharacterView = BUILTIN_CHARACTER

async function switchCharacter(next: CharacterView) {
  const token = switchGate.begin()
  const ok = await mountRenderer(next)
  if (!switchGate.accept(token)) return
  if (ok && switchGate.commit(next.id, token)) {
    const previous = committed
    committed = next
    try {
      await ipc.characterCommitSwitch(next.id)
      return
    } catch (err) {
      committed = previous
      console.error(err)
    }
  }
  if (!switchGate.accept(token)) return
  await mountRenderer(committed)
  void ipc.characterSwitchFailed(next.id).catch(() => {})
}

async function followCharacter(next: CharacterView | null) {
  if (!next || next.id === committed.id && next.modelUrl === committed.modelUrl) return
  switchGate.cancel()
  committed = next
  if (!await mountRenderer(next)) location.reload()
}

function retry() {
  location.reload()
}

function applySettings(s: Settings) {
  scale.value = s.pet.scale
  frameMode.value = s.pet.frameMode
  clickThrough.value = s.pet.clickThrough
  bubbleEnabled.value = s.pet.bubbleEnabled
  maxFps.value = s.pet.maxFps
  opacity.value = s.pet.opacity ?? 1
  positionLocked.value = !!s.pet.positionLocked
  width.value = Math.round(BASE_2D.width * scale.value)
  height.value = Math.round(BASE_2D.height * scale.value)
  renderer2d?.setMaxFps(maxFps.value)
  resizeRenderer()
}

const drag = usePetDrag({
  locked: () => positionLocked.value,
  onDragStart: () => {
    petStore.dragging = true
    interact('drag')
  },
  onDragEnd: () => {
    petStore.dragging = false
    if (!showingReminder()) interact('idle')
  },
})

const { dragging, menuOpen } = storeToRefs(petStore)

const hover = useHoverMenu(() => loadFailed.value || !settingsStore.settings?.pet.hoverMenu || dragging.value || menuOpen.value || petStore.bubbleVisible || !!status.value?.fullscreen)
const quick = hover.open
watch(() => petStore.bubbleVisible, visible => { if (visible) hover.close() })
useClickThrough({
  enabled: clickThrough,
  width,
  height,
  dragging,
  menuOpen: computed(() => menuOpen.value || quick.value),
})

let withUnlocked = (lines: string[]) => lines
const { mood, line, apply } = usePetMood(
  () => settingsStore.settings?.pet.personality,
  createDialogue(
    () => resolvePersonality(
      settingsStore.settings?.pet.personality,
      settingsStore.settings?.pet.flirtyDialogue ?? true,
    ),
    lines => withUnlocked(lines),
    (style, scene) => bond.rewards.value.has('greeting') ? rewardGreetings[style]?.[scene] : undefined,
  ),
  () => ({ id: activeCharacter.id, actions: availableActions(activeCharacter) }),
)
const bond = usePetFriendship(
  text => { if (bubbleEnabled.value && !showingReminder()) petStore.showBubble(text, 4000) },
  () => { if (!showingReminder()) { apply('finish'); interact('finish') } },
  {
    busy: () => !visible || showingReminder() || petStore.bubbleVisible || petStore.dragging ||
      petStore.menuOpen || quick.value || !!status.value?.resting || !!status.value?.fullscreen ||
      !!status.value?.quietUntil || !!status.value?.away,
    show: text => { if (bubbleEnabled.value) petStore.showBubble(text, 4500) },
  },
)
withUnlocked = bond.withUnlocked

const chatClock = createChatClock()
const tap = createTaps()
let visible = true

const { scheduleIdle, status, interact, taskDue, showingReminder } = usePetRoutine({
  line,
  apply,
  playMotion,
  setVisualOffsetX,
  say: (message, ms = 3500, kind) => {
    if (bubbleEnabled.value) petStore.showBubble(message, ms, kind)
  },
  chat() {
    if (!visible || quick.value || petStore.bubbleVisible || !bubbleEnabled.value ||
        !settingsStore.settings?.pet.smallTalk) return
    const scene = chatClock(new Date(), status.value, chatStorage(), settingsStore.settings.pet.chat)
    if (scene) petStore.showBubble(line(scene), 4500)
  },
  soundEnabled: () => settingsStore.settings?.reminder.sound ?? true,
})

function onPointerMove(e: PointerEvent) {
  void drag.onPointerMove(e)
  if (!petStore.dragging) {
    renderer2d?.onPointerMove(e.clientX, e.clientY)
  }
}

function whisper() {
  if (showingReminder()) return
  apply('whisper')
  interact('whisper')
  if (bubbleEnabled.value) petStore.showBubble(line('whisper'), 4500)
}

function onClick(e: MouseEvent) {
  if (!renderer2d || drag.shouldSuppressClick() || showingReminder()) return
  const response = tap(performance.now(), e.detail)
  if (e.detail > 1) return
  const kind = clickReaction(renderer2d.hitsHead(e.clientX, e.clientY), response)
  const scene = response ?? (kind === 'click_annoyed' ? 'annoyed' : kind === 'tap_head' ? 'head' : 'click')
  const decision = apply(scene)
  interact(decision.action)
  if (bubbleEnabled.value) petStore.showBubble(line(scene), 3500)
}

async function onDblClick() {
  if (drag.shouldSuppressClick()) return
  try {
    await ipc.panelShow()
  } catch (e) {
    console.error(e)
  }
}

async function onContextMenu(e: MouseEvent) {
  e.preventDefault()
  petStore.menuOpen = true
  try {
    const current = status.value ?? await ipc.reminderStatus()
    const display = reminderDisplay(current)
    const menu = await Menu.new({
      items: [
        {
          id: 'reminder_status',
          text: '久坐提醒：' + display.title,
          enabled: false,
        },
        {
          id: 'toggle_pet_reminders',
          text: current.enabled ? '关闭久坐提醒' : '开启久坐提醒',
          action: async () => {
            await settingsStore.patch({ reminder: { enabled: !current.enabled } })
          },
        },
        {
          id: 'panel',
          text: '打开面板',
          action: () => {
            void ipc.panelShow()
          },
        },
        {
          id: 'whisper',
          text: '说句悄悄话',
          enabled: true,
          action: whisper,
        },
        {
          id: 'confirm_break',
          text: '我已休息',
          action: bond.confirm,
        },
        {
          id: 'hide',
          text: '隐藏桌宠',
          action: async () => {
            await getCurrentWindow().hide()
          },
        },
        {
          id: 'quit',
          text: '退出',
          action: () => {
            void ipc.appQuit()
          },
        },
      ],
    })
    await menu.popup()
  } catch (err) {
    console.warn('菜单失败', err)
  } finally {
    petStore.menuOpen = false
  }
}

async function onWheel(e: WheelEvent) {
  if (!e.ctrlKey) return
  e.preventDefault()
  const next = Math.min(1.6, Math.max(0.6, scale.value + (e.deltaY > 0 ? -0.05 : 0.05)))
  scale.value = Number(next.toFixed(2))
  width.value = Math.round(BASE_2D.width * scale.value)
  height.value = Math.round(BASE_2D.height * scale.value)
  await ipc.petSetScale(scale.value)
  resizeRenderer()
}

function onWindowResize() {
  resizeRenderer()
}

onMounted(async () => {
  window.addEventListener('resize', onWindowResize)
  await settingsStore.load()
  const s = settingsStore.settings!
  applySettings(s)

  try {
    activeCharacter = await ipc.characterActive()
  } catch {
    activeCharacter = BUILTIN_CHARACTER
  }
  committed = activeCharacter
  if (!await mountRenderer(activeCharacter) && activeCharacter.id !== BUILTIN_CHARACTER.id) {
    activeCharacter = BUILTIN_CHARACTER
    if (await mountRenderer(BUILTIN_CHARACTER)) {
      committed = BUILTIN_CHARACTER
      await ipc.characterCommitSwitch(BUILTIN_CHARACTER.id).catch(e => console.error(e))
    }
  }
  unsubs.push(await listen<boolean>('pet://visibility', ({ payload }) => {
    visible = payload
    if (!payload) {
      hover.close()
      petStore.hideBubble()
    }
    if (payload) probe.request()
    renderer2d?.setVisible(payload)
  }))
  await ipc.petReady()
  if (!loadFailed.value) scheduleIdle()

  unsubs.push(
    await listen<string>('task://due', ({ payload }) => taskDue(payload)),
    await listen<{ kind: string }>('pet://reaction', (ev) => {
      if (ev.payload.kind === 'finish' && !showingReminder()) {
        apply('finish')
        interact('finish')
        if (bubbleEnabled.value) petStore.showBubble(line('finish'), 3500)
      }
    }),
  )

  unsubs.push(
    await listen<Settings>('settings://changed', async (ev) => {
      const next = ev.payload
      const styleChanged = next.pet.personality !== settingsStore.settings?.pet.personality ||
        next.pet.flirtyDialogue !== settingsStore.settings?.pet.flirtyDialogue
      if (!next.pet.bubbleEnabled || (styleChanged && !showingReminder())) {
        petStore.hideBubble()
      }
      if (!next.pet.hoverMenu) hover.close()
      settingsStore.settings = next
      applySettings(next)
    }),
    await listen<CharacterView>('character://prepare', ({ payload }) => {
      void switchCharacter(payload)
    }),
    await listen<CharacterView | null>('character://changed', ({ payload }) => {
      void followCharacter(payload)
    }),
  )
})

onUnmounted(() => {
  switchGate.cancel()
  renderGeneration++
  window.removeEventListener('resize', onWindowResize)
  unsubs.forEach((u) => u())
  void renderer2d?.dispose()
})
</script>

<template>
  <div
    class="pet-root"
    :class="{ frame: frameMode }"
    @pointerenter="hover.enter" @pointerleave="hover.close"
    @pointerdown="hover.close(); drag.onPointerDown($event)"
    @pointermove="onPointerMove"
    @pointerup="drag.onPointerUp"
    @click="onClick"
    @dblclick="onDblClick"
    @contextmenu="hover.close(); onContextMenu($event)"
    @wheel="onWheel"
  >
    <Bubble :warm="bond.rewards.value.has('bubble_color')" :kind="petStore.bubbleKind" :text="petStore.bubbleText" :visible="petStore.bubbleVisible" :flip-down="flipBubble" />
    <button v-if="loadFailed" class="retry" @pointerdown.stop @click.stop="retry">加载失败，点击重试</button>
    <canvas v-show="!loadFailed" :key="canvasKey" ref="canvasRef" class="canvas" :style="{ opacity }" />
    <PetQuickMenu v-if="quick" :status="status"
      :mood="status?.away ? '打盹中' : mood || '陪伴中'" @close="hover.close"
      @whisper="whisper" />
    <TrayMenuBridge />
  </div>
</template>

<style scoped>
.retry { position: absolute; top: 55%; left: 10%; width: 80%; background: #203138; color: white; border: none; border-radius: 10px; padding: 8px; }
.pet-root {
  width: 100%;
  height: 100%;
  position: relative;
  user-select: none;
}
.pet-root.frame {
  background: #1e1f24;
  border-radius: 16px;
  box-shadow: 0 12px 40px rgba(0, 0, 0, 0.35);
  overflow: hidden;
}
.canvas {
  width: 100%;
  height: 100%;
  display: block;
}
</style>
