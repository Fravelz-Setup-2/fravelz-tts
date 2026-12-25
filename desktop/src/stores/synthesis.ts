import { defineStore } from 'pinia'
import { computed, ref, shallowRef } from 'vue'
import { ipc } from '../lib/ipc'
import type { AppError, EngineKind, Progress, SynthEvent, SynthInput } from '../lib/types'
import { useCatalog } from './catalog'
import { useMessages } from './messages'
import { usePlayer } from './player'
import { useSettings } from './settings'

interface Job {
  /** Motor con el que se pidió, que puede no ser ya el elegido. */
  engine: EngineKind
  startedAt: number
  /** Llega con `started` o con la respuesta, lo que ocurra antes. */
  id: string | null
}

const EXTERNAL = ['NETWORK', 'EDGE_REJECTED', 'TIMEOUT']
/** Fallos pasajeros: tiene sentido volver a intentarlo sin cambiar nada. */
const RETRYABLE = [...EXTERNAL, 'ENGINE_FAILED', 'OUT_OF_MEMORY', 'IO', 'BUSY']

/** Guion y trabajo activo. Solo hay uno a la vez. */
export const useSynthesis = defineStore('synthesis', () => {
  const catalog = useCatalog()
  const messages = useMessages()
  const player = usePlayer()
  const settings = useSettings()

  const text = ref('')
  const textError = ref<string>()
  const job = shallowRef<Job | null>(null)
  /** Solo lo cuentan los modelos locales de Python. */
  const progress = shallowRef<Progress | null>(null)
  const cancelling = ref(false)
  const running = computed(() => job.value !== null)
  const problem = computed(() => {
    const { engine, clone } = settings.values
    return (
      catalog.problem(engine, settings.voiceId) ??
      (engine === 'chatterbox' ? catalog.referenceProblem(clone.reference) : null)
    )
  })

  function fail(error: AppError, engine: EngineKind) {
    if (error.code === 'EMPTY_TEXT') return void (textError.value = error.message)
    const offerLocal =
      engine === 'online' && EXTERNAL.includes(error.code) && !catalog.problem('offline', settings.values.offlineVoice)
    messages.showError(error, offerLocal, !offerLocal && RETRYABLE.includes(error.code))
    // Pudo desaparecer un motor desde la última comprobación.
    if (['ENGINE_MISSING', 'MODEL_MISSING', 'REFERENCE_MISSING'].includes(error.code)) void catalog.refresh()
  }

  function onEvent(own: Job, event: SynthEvent) {
    // Un trabajo ya cerrado no puede tocar al siguiente.
    if (job.value !== own) return
    if (event.type === 'started') return identify(own, event.jobId)
    if (event.type === 'progress') return void (progress.value = event)
    job.value = null
    cancelling.value = false
    if (event.type === 'finished') {
      player.load(event)
      messages.show({ kind: 'success', title: 'Audio listo', detail: event.name })
    } else if (event.type === 'cancelled') messages.show({ kind: 'info', title: 'Síntesis cancelada' })
    else fail(event.error, own.engine)
  }

  function identify(own: Job, id: string) {
    if (job.value !== own || own.id !== null) return
    own.id = id
    if (cancelling.value) sendCancel(id)
  }

  function sendCancel(id: string) {
    ipc.synthCancel(id).catch((error: AppError) => {
      cancelling.value = false
      messages.showError(error)
    })
  }

  async function start() {
    if (job.value) return
    textError.value = text.value.trim() ? undefined : 'Escribe o pega un texto primero'
    if (textError.value) return
    if (problem.value) return messages.showError(problem.value)
    messages.clear()
    const own: Job = { engine: settings.values.engine, startedAt: Date.now(), id: null }
    job.value = own
    progress.value = null
    cancelling.value = false
    try {
      const input: SynthInput = { text: text.value, voiceId: settings.voiceId, ratePercent: settings.values.ratePercent }
      if (own.engine === 'chatterbox') input.clone = settings.values.clone
      identify(own, await ipc.synthStart(input, (event) => onEvent(own, event)))
    } catch (error) {
      if (job.value !== own) return
      job.value = null
      cancelling.value = false
      fail(error as AppError, own.engine)
    }
  }

  /** Si Rust aún no ha dado el identificador, se cancela en cuanto llegue. */
  function cancel() {
    if (!job.value || cancelling.value) return
    cancelling.value = true
    if (job.value.id) sendCancel(job.value.id)
  }

  function startWithLocal() {
    settings.update({ engine: 'offline' })
    return start()
  }

  return { text, textError, job, progress, running, cancelling, problem, start, cancel, startWithLocal }
})
