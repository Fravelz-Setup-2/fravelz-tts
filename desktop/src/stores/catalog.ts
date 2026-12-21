import { defineStore } from 'pinia'
import { computed, ref, shallowRef } from 'vue'
import { ipc } from '../lib/ipc'
import type { AppError, EngineKind, EnginesStatus, Reference, Voice } from '../lib/types'
import { useMessages } from './messages'

/** Voces, motores y modelos disponibles. */
export const useCatalog = defineStore('catalog', () => {
  const messages = useMessages()
  const voices = shallowRef<Voice[]>([])
  const status = shallowRef<EnginesStatus | null>(null)
  const references = shallowRef<Reference[] | null>(null)
  const checking = ref(false)
  let again = false

  /** De los motores locales de Python avisa `synthesis.problem` cuando se eligen. */
  const incomplete = computed(
    () =>
      !!status.value &&
      (!status.value.online.available || !status.value.offline.available || Object.values(status.value.models).includes(false)),
  )

  const voicesOf = (engine: EngineKind) => voices.value.filter((voice) => voice.engine === engine)
  function installed(voice: Voice) {
    if (!status.value) return true
    if (voice.piperModel) return status.value.models[voice.piperModel] !== false
    // Si falta el motor entero, el aviso es ese y no el de cada voz.
    return !status.value[voice.engine].available || !status.value.missingVoices[voice.id]
  }

  /** Por qué no se puede generar con esa voz, o `null`. Mientras no se sabe el
   *  estado se deja pasar: Rust lo vuelve a comprobar. */
  function problem(engine: EngineKind, voiceId: string): AppError | null {
    if (!status.value) return null
    const { available, error } = status.value[engine]
    if (!available) return error ?? { code: 'ENGINE_MISSING', message: 'El motor no está disponible', hint: null }
    const voice = voices.value.find((v) => v.id === voiceId)
    if (!voice || installed(voice)) return null
    return status.value.missingVoices[voiceId] ?? {
      code: 'MODEL_MISSING',
      message: 'Esta voz no está instalada',
      hint: status.value.modelsHint,
    }
  }

  /** Por qué no se puede clonar esa referencia, o `null`. */
  function referenceProblem(id: string): AppError | null {
    if (!references.value || references.value.some((r) => r.id === id && r.durationMs !== null)) return null
    return {
      code: 'REFERENCE_MISSING',
      message: `No se puede leer la referencia ${id.split('/').at(-1)}`,
      hint: 'Elige otro audio de referencia o revisa su carpeta en «Rutas de los motores…»',
    }
  }

  async function refresh() {
    // Si algo cambia durante una comprobación, hace falta otra al terminar.
    if (checking.value) return void (again = true)
    checking.value = true
    try {
      do {
        again = false
        ;[status.value, references.value] = await Promise.all([ipc.enginesStatus(), ipc.references()])
      } while (again)
    } catch (error) {
      messages.showError(error as AppError)
    } finally {
      checking.value = false
    }
  }

  async function load() {
    const loading = refresh()
    try {
      voices.value = await ipc.voices()
    } catch (error) {
      messages.showError(error as AppError)
    }
    await loading
  }

  return {
    voices, status, references, checking, incomplete,
    voicesOf, installed, problem, referenceProblem, refresh, load,
  }
})
