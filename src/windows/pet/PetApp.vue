<script setup lang="ts">
import { Menu } from '@tauri-apps/api/menu'
import { listen } from '@tauri-apps/api/event'
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { storeToRefs } from 'pinia'
import Bubble from '../../components/Bubble.vue'
import TrayMenuBridge from '../../components/TrayMenuBridge.vue'
import * as ipc from '../../api/ipc'
import dialogues from '../../assets/dialogues.json'
import { useClickThrough } from '../../composables/useClickThrough'
import { usePetDrag } from '../../composables/usePetDrag'
import { useReminder } from '../../composables/useReminder'
import { usePetStore } from '../../stores/pet'
import { useSettingsStore } from '../../stores/settings'
import { PetRenderer } from '../../three/PetRenderer'

const canvasRef = ref<HTMLCanvasElement | null>(null)
const settingsStore = useSettingsStore()
const petStore = usePetStore()
const width = ref(300)
const height = ref(360)
const scale = ref(1)
const frameMode = ref(false)
const clickThrough = ref(true)
const bubbleEnabled = ref(true)
let renderer: PetRenderer | null = null
let idleTimer: number | null = null
let unsubs: Array<() => void> = []

const flipBubble = computed(() => false)

function pick(list: string[]) {
  return list[Math.floor(Math.random() * list.length)] ?? ''
}

const drag = usePetDrag({
  onDragStart: () => {
    petStore.dragging = true
    renderer?.anim?.play('drag', { loop: true, priority: 80 })
  },
  onDragEnd: () => {
    petStore.dragging = false
    renderer?.anim?.play('idle', { loop: true })
  },
})

const { bubbleVisible, dragging, menuOpen } = storeToRefs(petStore)

useClickThrough({
  enabled: clickThrough,
  width,
  height,
  scale,
  bubbleVisible,
  dragging,
  menuOpen,
})

useReminder({
  soundEnabled: () => settingsStore.settings?.reminder.sound ?? true,
  onFired: (p) => {
    renderer?.anim?.play('remind', { loop: false, priority: 100 })
    if (bubbleEnabled.value) petStore.showBubble(pick(dialogues.remind), 3500)
    void p
  },
  onMaskClosed: () => {
    renderer?.anim?.play('stretch', { loop: false })
  },
})

function scheduleIdle() {
  if (idleTimer) clearTimeout(idleTimer)
  const wait = 8000 + Math.random() * 12000
  idleTimer = window.setTimeout(() => {
    if (petStore.dragging || petStore.menuOpen) {
      scheduleIdle()
      return
    }
    const r = Math.random()
    if (r < 0.6) {
      renderer?.anim?.play('idle_alt', { loop: true })
      setTimeout(() => renderer?.anim?.play('idle', { loop: true }), 4000)
    } else if (r < 0.8) {
      if (bubbleEnabled.value) petStore.showBubble(pick(dialogues.longIdle))
    } else if (r < 0.95) {
      const dir = Math.random() < 0.5 ? 'walk_left' : 'walk_right'
      renderer?.anim?.play(dir, { loop: true })
      const sign = dir === 'walk_left' ? -1 : 1
      renderer?.setVisualOffsetX(sign * 0.08)
      setTimeout(() => {
        renderer?.setVisualOffsetX(0)
        renderer?.anim?.play('idle', { loop: true })
      }, 1600)
    } else {
      renderer?.anim?.play('sleep', { loop: true })
      const sleepMs = 30000 + Math.random() * 60000
      setTimeout(() => renderer?.anim?.play('idle', { loop: true }), sleepMs)
    }
    scheduleIdle()
  }, wait)
}

async function onClick() {
  if (drag.shouldSuppressClick()) return
  const kind = renderer?.anim?.onClick() ?? 'click_happy'
  if (!bubbleEnabled.value) return
  petStore.showBubble(pick(kind === 'click_annoyed' ? dialogues.annoyed : dialogues.click))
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
    const menu = await Menu.new({
      items: [
        {
          id: 'panel',
          text: '打开面板',
          action: () => {
            void ipc.panelShow()
          },
        },
        {
          id: 'settings',
          text: '打开设置',
          action: () => {
            void ipc.panelShow()
          },
        },
        {
          id: 'hide',
          text: '隐藏桌宠',
          action: async () => {
            const { getCurrentWindow } = await import('@tauri-apps/api/window')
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
  width.value = Math.round(300 * scale.value)
  height.value = Math.round(360 * scale.value)
  await ipc.petSetScale(scale.value)
  renderer?.resize()
}

onMounted(async () => {
  await settingsStore.load()
  const s = settingsStore.settings!
  scale.value = s.pet.scale
  frameMode.value = s.pet.frameMode
  clickThrough.value = s.pet.clickThrough
  bubbleEnabled.value = s.pet.bubbleEnabled
  width.value = Math.round(300 * scale.value)
  height.value = Math.round(360 * scale.value)

  if (canvasRef.value) {
    renderer = new PetRenderer(canvasRef.value)
    renderer.setMaxFps(s.pet.maxFps)
    await renderer.load('default')
    await ipc.petReady()
    scheduleIdle()
  }

  unsubs.push(
    await listen<{ kind: string }>('pet://reaction', (ev) => {
      if (ev.payload.kind === 'finish' && bubbleEnabled.value) {
        petStore.showBubble(pick(dialogues.finish))
        renderer?.anim?.play('click_happy', { loop: false })
      }
    }),
  )
})

onUnmounted(() => {
  if (idleTimer) clearTimeout(idleTimer)
  unsubs.forEach((u) => u())
  renderer?.dispose()
})
</script>

<template>
  <div
    class="pet-root"
    :class="{ frame: frameMode }"
    @pointerdown="drag.onPointerDown"
    @pointermove="drag.onPointerMove"
    @pointerup="drag.onPointerUp"
    @click="onClick"
    @dblclick="onDblClick"
    @contextmenu="onContextMenu"
    @wheel="onWheel"
  >
    <Bubble :text="petStore.bubbleText" :visible="petStore.bubbleVisible" :flip-down="flipBubble" />
    <canvas ref="canvasRef" class="canvas" />
    <TrayMenuBridge />
  </div>
</template>

<style scoped>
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
