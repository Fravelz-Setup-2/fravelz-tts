import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { useCatalog } from '../../src/stores/catalog'
import { useMessages } from '../../src/stores/messages'
import { usePlayer } from '../../src/stores/player'
import { useSettings } from '../../src/stores/settings'
import { useSynthesis } from '../../src/stores/synthesis'
import { channel, ipc, status } from './mock-ipc'

vi.mock('../../src/lib/ipc', async () => ({ ...(await import('./mock-ipc')), toAppError: (e: unknown) => e }))

const flush = () => new Promise((r) => setTimeout(r))

beforeEach(async () => {
  vi.clearAllMocks()
  ipc.enginesStatus.mockImplementation(async () => status())
  setActivePinia(createPinia())
  await useSettings().load()
  await useCatalog().load()
})

describe('settings', () => {
  it('cada motor recuerda su última voz', async () => {
    const settings = useSettings()
    settings.chooseVoice('es-MX-DaliaNeural')
    settings.update({ engine: 'offline' })
    expect(settings.voiceId).toBe('piper-davefx')
    settings.chooseVoice('piper-mls9972')
    expect(settings.values.onlineVoice).toBe('es-MX-DaliaNeural')
    settings.update({ engine: 'online' })
    expect(settings.voiceId).toBe('es-MX-DaliaNeural')
    await flush()
    expect(ipc.saveSettings).toHaveBeenLastCalledWith(expect.objectContaining({ offlineVoice: 'piper-mls9972', engine: 'online' }))
  })
  it('Kokoro recuerda su voz y los demás motores no la pisan', () => {
    const settings = useSettings()
    settings.update({ engine: 'kokoro' })
    settings.chooseVoice('kokoro-ef_dora')
    expect(settings.voiceId).toBe('kokoro-ef_dora')
    settings.update({ engine: 'chatterbox' })
    settings.chooseVoice('chatterbox-clon')
    expect(settings.voiceId).toBe('chatterbox-clon')
    settings.update({ engine: 'melo' })
    expect(settings.voiceId).toBe('melo-es')
    expect(settings.values).toMatchObject({ onlineVoice: 'es-CO-GonzaloNeural', offlineVoice: 'piper-davefx', kokoroVoice: 'kokoro-ef_dora' })
  })
  it('si no puede leerlas usa los valores por defecto y lo avisa', async () => {
    setActivePinia(createPinia())
    ipc.settings.mockRejectedValueOnce({ code: 'IO', message: 'Sin permiso', hint: null })
    const settings = useSettings()
    await settings.load()
    expect(settings.values.engine).toBe('online')
    expect(useMessages().current?.title).toBe('Sin permiso')
  })
})

describe('catalog', () => {
  it('sin Piper el motor local tiene un problema y el catálogo está incompleto', async () => {
    const catalog = useCatalog()
    expect(catalog.incomplete).toBe(false)
    expect(catalog.problem('offline', 'piper-davefx')).toBeNull()
    ipc.enginesStatus.mockResolvedValueOnce(
      status({ offline: { available: false, version: null, error: { code: 'ENGINE_MISSING', message: 'Piper no está instalado', hint: 'Ejecuta: x' } } }),
    )
    await catalog.refresh()
    expect(catalog.incomplete).toBe(true)
    expect(catalog.problem('offline', 'piper-davefx')?.code).toBe('ENGINE_MISSING')
    expect(catalog.problem('online', 'es-CO-GonzaloNeural')).toBeNull()
  })
  it('una voz local sin modelo no se puede usar', async () => {
    const catalog = useCatalog()
    ipc.enginesStatus.mockResolvedValueOnce(status({ models: { 'es_ES-davefx-medium': true, 'es_ES-mls_9972-low': false } }))
    await catalog.refresh()
    expect(catalog.problem('offline', 'piper-davefx')).toBeNull()
    expect(catalog.problem('offline', 'piper-mls9972')).toMatchObject({ code: 'MODEL_MISSING', hint: 'Ejecuta: bash scripts/install-voices.sh' })
    expect(catalog.installed(catalog.voices.find((v) => v.id === 'piper-mls9972')!)).toBe(false)
  })
})

describe('catalog: motores locales', () => {
  it('MeloTTS explica por qué falta y las voces de Kokoro sin descargar también', () => {
    const catalog = useCatalog()
    expect(catalog.problem('melo', 'melo-es')?.message).toContain('los pesos sí están en caché')
    expect(catalog.problem('kokoro', 'kokoro-em_alex')).toBeNull()
    expect(catalog.problem('kokoro', 'kokoro-ef_dora')).toMatchObject({ code: 'MODEL_MISSING', hint: expect.stringContaining('ef_dora.pt') })
    // Que falte uno opcional no cuenta como instalación incompleta.
    expect(catalog.incomplete).toBe(false)
  })
  it('sin el entorno de Kokoro el problema es el motor, no cada voz', async () => {
    const catalog = useCatalog()
    const error = { code: 'ENGINE_MISSING' as const, message: 'Falta el entorno de Kokoro', hint: null }
    ipc.enginesStatus.mockResolvedValueOnce(
      status({ kokoro: { available: false, version: null, error }, missingVoices: { 'kokoro-em_alex': error } }),
    )
    await catalog.refresh()
    expect(catalog.installed(catalog.voices.find((v) => v.id === 'kokoro-em_alex')!)).toBe(true)
    expect(catalog.problem('kokoro', 'kokoro-em_alex')).toBe(error)
  })
  it('un cambio durante una comprobación provoca otra', async () => {
    const catalog = useCatalog()
    ipc.enginesStatus.mockClear()
    const first = catalog.refresh()
    void catalog.refresh()
    void catalog.refresh()
    await first
    expect(ipc.enginesStatus).toHaveBeenCalledTimes(2)
  })
})

describe('synthesis', () => {
  it('el progreso no cierra el trabajo y se borra en el siguiente', async () => {
    const synthesis = useSynthesis()
    synthesis.text = 'Hola'
    await synthesis.start()
    channel.send({ type: 'progress', stage: 'synthesizing', current: 1, total: 3 })
    expect(synthesis.running).toBe(true)
    expect(synthesis.progress).toMatchObject({ current: 1, total: 3 })
    channel.send({ type: 'cancelled' })
    await synthesis.start()
    expect(synthesis.progress).toBeNull()
  })
  it('Chatterbox envía sus parámetros y no arranca sin una referencia legible', async () => {
    const synthesis = useSynthesis()
    const settings = useSettings()
    settings.update({ engine: 'chatterbox' })
    synthesis.text = 'Hola'
    for (const reference of ['no-existe.wav', 'rota.wav']) {
      settings.updateClone({ reference })
      await synthesis.start()
      expect(synthesis.problem?.code).toBe('REFERENCE_MISSING')
    }
    expect(ipc.synthStart).not.toHaveBeenCalled()
    settings.updateClone({ reference: 'ref.wav', exaggeration: 0.7 })
    await synthesis.start()
    expect(ipc.synthStart).toHaveBeenCalledWith(
      expect.objectContaining({ voiceId: 'chatterbox-clon', clone: expect.objectContaining({ reference: 'ref.wav', exaggeration: 0.7, cfgWeight: 0.4 }) }),
      expect.any(Function),
    )
  })
  it('sin texto marca el campo y no llama a Rust', async () => {
    const synthesis = useSynthesis()
    synthesis.text = '   '
    await synthesis.start()
    expect(synthesis.textError).toBe('Escribe o pega un texto primero')
    expect(ipc.synthStart).not.toHaveBeenCalled()
  })
  it('con el motor no disponible avisa y no llama a Rust', async () => {
    ipc.enginesStatus.mockResolvedValueOnce(
      status({ offline: { available: false, version: null, error: { code: 'ENGINE_MISSING', message: 'Piper no está instalado', hint: null } } }),
    )
    await useCatalog().refresh()
    useSettings().update({ engine: 'offline' })
    const synthesis = useSynthesis()
    synthesis.text = 'Hola'
    await synthesis.start()
    expect(ipc.synthStart).not.toHaveBeenCalled()
    expect(useMessages().current).toMatchObject({ kind: 'error', title: 'Piper no está instalado' })
  })
  it('envía texto, voz y velocidad, y al terminar muestra el audio sin pedir que suene', async () => {
    const synthesis = useSynthesis()
    useSettings().update({ ratePercent: 80 })
    synthesis.text = 'Hola mundo'
    await synthesis.start()
    expect(ipc.synthStart).toHaveBeenCalledWith({ text: 'Hola mundo', voiceId: 'es-CO-GonzaloNeural', ratePercent: 80 }, expect.any(Function))
    expect(synthesis.running).toBe(true)
    channel.send({ type: 'finished', outputId: 'o1', name: 'a.mp3', durationMs: 5000 })
    expect(synthesis.running).toBe(false)
    expect(usePlayer().output).toMatchObject({ outputId: 'o1', durationMs: 5000 })
    expect(useMessages().current).toMatchObject({ kind: 'success', detail: 'a.mp3' })
    expect(ipc.audioPlay).not.toHaveBeenCalled()
  })
  it('un segundo Generar mientras trabaja no lanza otro trabajo', async () => {
    const synthesis = useSynthesis()
    synthesis.text = 'Hola'
    await synthesis.start()
    await synthesis.start()
    expect(ipc.synthStart).toHaveBeenCalledTimes(1)
  })
  it('cancelar antes de tener el identificador lo envía cuando llega', async () => {
    let resolve!: (id: string) => void
    ipc.synthStart.mockImplementationOnce(async (_i, onEvent) => {
      channel.send = onEvent
      return new Promise<string>((r) => (resolve = r))
    })
    const synthesis = useSynthesis()
    synthesis.text = 'Hola'
    const started = synthesis.start()
    synthesis.cancel()
    expect(ipc.synthCancel).not.toHaveBeenCalled()
    expect(synthesis.cancelling).toBe(true)
    resolve('7')
    await started
    expect(ipc.synthCancel).toHaveBeenCalledWith('7')
    channel.send({ type: 'cancelled' })
    expect(synthesis.running).toBe(false)
    expect(useMessages().current?.title).toBe('Síntesis cancelada')
  })
  it('los eventos de un trabajo cerrado no tocan al siguiente', async () => {
    const synthesis = useSynthesis()
    synthesis.text = 'Hola'
    await synthesis.start()
    const old = channel.send
    old({ type: 'cancelled' })
    await synthesis.start()
    old({ type: 'finished', outputId: 'viejo', name: 'v.mp3', durationMs: 1 })
    expect(synthesis.running).toBe(true)
    expect(usePlayer().output).toBeNull()
  })
  it('sin red en línea ofrece Piper, con el motor del trabajo y no el elegido', async () => {
    const synthesis = useSynthesis()
    synthesis.text = 'Hola'
    await synthesis.start()
    useSettings().update({ engine: 'offline' })
    channel.send({ type: 'failed', error: { code: 'NETWORK', message: 'Sin red', hint: 'Usa Piper' } })
    expect(useMessages().current).toMatchObject({ kind: 'error', title: 'Sin red', detail: 'Usa Piper', offerLocal: true })
  })
  it('sin red no ofrece Piper si Piper también falta', async () => {
    ipc.enginesStatus.mockResolvedValueOnce(
      status({ offline: { available: false, version: null, error: { code: 'ENGINE_MISSING', message: 'No Piper', hint: null } } }),
    )
    await useCatalog().refresh()
    const synthesis = useSynthesis()
    synthesis.text = 'Hola'
    await synthesis.start()
    channel.send({ type: 'failed', error: { code: 'NETWORK', message: 'Sin red', hint: null } })
    expect(useMessages().current?.offerLocal).toBe(false)
  })
  it('«Generar con el motor local» cambia el motor y vuelve a generar', async () => {
    const synthesis = useSynthesis()
    synthesis.text = 'Hola'
    await synthesis.startWithLocal()
    expect(useSettings().values.engine).toBe('offline')
    expect(ipc.synthStart).toHaveBeenLastCalledWith(expect.objectContaining({ voiceId: 'piper-davefx' }), expect.any(Function))
  })
  it('un motor que desaparece fuerza a comprobar de nuevo', async () => {
    const synthesis = useSynthesis()
    synthesis.text = 'Hola'
    await synthesis.start()
    ipc.enginesStatus.mockClear()
    channel.send({ type: 'failed', error: { code: 'MODEL_MISSING', message: 'Falta el modelo', hint: null } })
    expect(ipc.enginesStatus).toHaveBeenCalledTimes(1)
  })
})

describe('player', () => {
  const load = () => usePlayer().load({ outputId: 'o1', name: 'a.mp3', durationMs: 10_000 })

  it('sin audio, reproducir solo informa', async () => {
    await usePlayer().toggle()
    expect(ipc.audioPlay).not.toHaveBeenCalled()
    expect(useMessages().current?.kind).toBe('info')
  })
  it('alterna entre reproducir, pausar y reanudar según el estado de Rust', async () => {
    const player = usePlayer()
    load()
    await player.toggle()
    expect(ipc.audioPlay).toHaveBeenCalledWith('o1')
    player.onState('playing')
    await player.toggle()
    expect(ipc.audioPause).toHaveBeenCalled()
    player.onState('paused')
    await player.toggle()
    expect(ipc.audioResume).toHaveBeenCalled()
  })
  it('el salto se limita a la duración', async () => {
    const player = usePlayer()
    load()
    player.seek(99_999)
    expect(player.positionMs).toBe(10_000)
    player.seek(-5)
    await flush()
    expect(ipc.audioSeek).toHaveBeenLastCalledWith(0)
  })
  it('guardar como informa de la ruta y no abre dos diálogos', async () => {
    const player = usePlayer()
    load()
    let resolve!: (p: string | null) => void
    ipc.saveAs.mockImplementationOnce(() => new Promise((r) => (resolve = r)))
    const first = player.saveAs()
    await player.saveAs()
    expect(ipc.saveAs).toHaveBeenCalledTimes(1)
    resolve('/tmp/x.mp3')
    await first
    expect(useMessages().current).toMatchObject({ kind: 'success', detail: '/tmp/x.mp3' })
  })
  it('cancelar el diálogo no muestra nada y un error se avisa', async () => {
    const player = usePlayer()
    load()
    useMessages().clear()
    ipc.saveAs.mockResolvedValueOnce(null)
    await player.saveAs()
    expect(useMessages().current).toBeNull()
    ipc.openFolder.mockRejectedValueOnce({ code: 'IO', message: 'No se pudo abrir', hint: null })
    await player.openFolder()
    expect(useMessages().current?.title).toBe('No se pudo abrir')
  })
})
