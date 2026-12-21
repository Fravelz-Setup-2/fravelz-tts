import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import { ipc } from '../lib/ipc'
import { latest } from '../lib/latest'
import type { AppError, CloneOptions, Settings } from '../lib/types'
import { useMessages } from './messages'

/** Los valores de `clonar.py`. */
export const CLONE_DEFAULTS: CloneOptions = {
  reference: 'ref_clean.wav',
  exaggeration: 0.55,
  cfgWeight: 0.4,
  temperature: 0.75,
  language: 'es',
}

/** Preferencias. Rust las guarda; aquí se cambian al momento. */
export const useSettings = defineStore('settings', () => {
  const messages = useMessages()
  const values = ref<Settings>({
    theme: 'sistema',
    engine: 'online',
    ratePercent: 100,
    onlineVoice: 'es-CO-GonzaloNeural',
    offlineVoice: 'piper-davefx',
    kokoroVoice: 'kokoro-em_alex',
    clone: CLONE_DEFAULTS,
    edgeCliPath: null,
    enginePaths: { kokoroPython: null, chatterboxPython: null, meloPython: null, referencesDir: null, hfCache: null },
    customReference: null,
  })
  /** Cada motor recuerda su última voz. */
  const voiceId = computed(() => {
    const { engine, onlineVoice, offlineVoice, kokoroVoice } = values.value
    return {
      online: onlineVoice,
      offline: offlineVoice,
      kokoro: kokoroVoice,
      // Solo tienen una.
      chatterbox: 'chatterbox-clon',
      melo: 'melo-es',
    }[engine]
  })

  const save = latest(async (settings: Settings) => {
    try {
      await ipc.saveSettings(settings)
    } catch (error) {
      messages.showError(error as AppError)
    }
  })

  async function load() {
    try {
      values.value = await ipc.settings()
    } catch (error) {
      messages.showError(error as AppError)
    }
  }

  function update(patch: Partial<Settings>) {
    values.value = { ...values.value, ...patch }
    save(values.value)
  }

  function chooseVoice(id: string) {
    const { engine } = values.value
    if (engine === 'online') update({ onlineVoice: id })
    else if (engine === 'offline') update({ offlineVoice: id })
    else if (engine === 'kokoro') update({ kokoroVoice: id })
  }

  const updateClone = (patch: Partial<CloneOptions>) => update({ clone: { ...values.value.clone, ...patch } })

  /** Recoge lo que solo cambia Rust, sin pisar lo que la ventana aún no ha guardado. */
  function adopt({ enginePaths, customReference }: Settings) {
    values.value = { ...values.value, enginePaths, customReference }
  }
  /** Rechaza con un `AppError`. */
  async function chooseReference() {
    const saved = await ipc.chooseReference()
    if (!saved) return false
    adopt(saved)
    updateClone({ reference: saved.clone.reference })
    return true
  }

  return { values, voiceId, load, update, updateClone, chooseVoice, chooseReference, adopt }
})
