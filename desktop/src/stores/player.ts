import { defineStore } from 'pinia'
import { computed, ref, shallowRef } from 'vue'
import { ipc } from '../lib/ipc'
import { latest } from '../lib/latest'
import type { AppError, Output, PlaybackState, Position } from '../lib/types'
import { useMessages } from './messages'

/** Reflejo del reproductor, que vive en Rust, y acciones sobre el último audio. */
export const usePlayer = defineStore('player', () => {
  const messages = useMessages()
  const output = shallowRef<Output | null>(null)
  const state = ref<PlaybackState>('stopped')
  const positionMs = ref(0)
  const durationMs = ref(0)
  const saving = ref(false)
  const opening = ref(false)
  const playing = computed(() => state.value === 'playing')

  async function attempt(action: () => Promise<void>) {
    try {
      await action()
    } catch (error) {
      messages.showError(error as AppError)
    }
  }

  /** Rust lo reproduce por su cuenta: aquí solo se muestra. */
  function load(next: Output) {
    output.value = next
    positionMs.value = 0
    durationMs.value = next.durationMs
  }
  const onState = (next: PlaybackState) => void (state.value = next)
  function onPosition(position: Position) {
    positionMs.value = position.positionMs
    durationMs.value = position.durationMs
  }

  const toggle = () =>
    attempt(async () => {
      const current = output.value
      if (!current) messages.show({ kind: 'info', title: 'Todavía no hay ningún audio que reproducir' })
      else if (state.value === 'playing') await ipc.audioPause()
      else if (state.value === 'paused') await ipc.audioResume()
      else await ipc.audioPlay(current.outputId)
    })
  const stop = () => attempt(() => ipc.audioStop())

  const sendSeek = latest((ms: number) => attempt(() => ipc.audioSeek(ms)))
  function seek(ms: number) {
    const target = Math.round(Math.min(Math.max(ms, 0), durationMs.value))
    positionMs.value = target
    sendSeek(target)
  }

  const saveAs = () =>
    attempt(async () => {
      const current = output.value
      if (!current) return messages.show({ kind: 'info', title: 'Genera un audio antes de guardarlo' })
      // Con el diálogo abierto, otro Ctrl+S abriría un segundo.
      if (saving.value) return
      saving.value = true
      try {
        const path = await ipc.saveAs(current.outputId)
        if (path) messages.show({ kind: 'success', title: 'Copia guardada', detail: path })
      } finally {
        saving.value = false
      }
    })
  async function openFolder() {
    if (opening.value) return
    opening.value = true
    await attempt(() => ipc.openFolder())
    opening.value = false
  }

  return {
    output, state, positionMs, durationMs, saving, opening, playing,
    load, onState, onPosition, toggle, stop, seek, saveAs, openFolder,
  }
})
