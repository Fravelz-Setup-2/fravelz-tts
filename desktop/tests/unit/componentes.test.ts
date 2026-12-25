import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'
import CatalogNotice from '../../src/components/CatalogNotice.vue'
import CloneControls from '../../src/components/CloneControls.vue'
import EnginePaths from '../../src/components/EnginePaths.vue'
import EngineSelector from '../../src/components/EngineSelector.vue'
import GenerateButton from '../../src/components/GenerateButton.vue'
import RateControl from '../../src/components/RateControl.vue'
import StatusMessage from '../../src/components/StatusMessage.vue'
import VoiceSelect from '../../src/components/VoiceSelect.vue'
import BarraReproduccion from '../../src/components/ui/BarraReproduccion.vue'
import type { SynthEvent } from '../../src/lib/types'
import { useCatalog } from '../../src/stores/catalog'
import { useMessages } from '../../src/stores/messages'
import { useSettings } from '../../src/stores/settings'
import { useSynthesis } from '../../src/stores/synthesis'
import { channel, ipc, SETTINGS, status } from './mock-ipc'

vi.mock('../../src/lib/ipc', async () => ({ ...(await import('./mock-ipc')), toAppError: (e: unknown) => e }))

let pinia: ReturnType<typeof createPinia>
beforeEach(async () => {
  vi.clearAllMocks()
  ipc.enginesStatus.mockImplementation(async () => status())
  pinia = createPinia()
  setActivePinia(pinia)
  await useSettings().load()
  await useCatalog().load()
})
// eslint-disable-next-line @typescript-eslint/no-explicit-any
const montar = (c: any, props: Record<string, unknown> = {}) =>
  mount(c, { props, global: { plugins: [pinia] }, attachTo: document.body })

describe('EngineSelector', () => {
  it('usa radios nativos dentro de un fieldset con leyenda', () => {
    const w = montar(EngineSelector)
    expect(w.find('fieldset legend').text()).toContain('Motor')
    expect(w.findAll('fieldset input[type="radio"]')).toHaveLength(5)
    expect(w.text()).toContain('servicio de Microsoft')
  })
  it('dice de cada motor si usa la red, cómo de rápido es y por qué falta', () => {
    const filas = montar(EngineSelector).findAll('label').map((l) => l.text())
    expect(filas[0]).toContain('En línea')
    expect(filas[2]).toContain('Sin red · rápido')
    expect(filas[3]).toContain('Sin red · lento')
    expect(filas[4]).toBe('MeloTTS (no disponible)Falta el paquete melo en un entorno local; los pesos sí están en caché')
  })
  it('cambiar a Piper guarda el motor y avisa si falta Piper, con la orden para instalarlo', async () => {
    ipc.enginesStatus.mockResolvedValue(
      status({
        offline: {
          available: false,
          version: null,
          error: { code: 'ENGINE_MISSING', message: 'Piper no está instalado', hint: 'Ejecuta: bash scripts/install-voices.sh' },
        },
      }),
    )
    await useCatalog().refresh()
    const w = montar(EngineSelector)
    expect(w.text()).toContain('Piper (no disponible)')
    expect(w.find('code').exists()).toBe(false)
    await w.findAll('input[type="radio"]')[1]!.setValue(true)
    expect(useSettings().values.engine).toBe('offline')
    expect(w.text()).toContain('Piper no está instalado')
    expect(w.find('code').text()).toBe('bash scripts/install-voices.sh')
    // El aviso se deriva del motor: al volver a edge-tts desaparece.
    await w.findAll('input[type="radio"]')[0]!.setValue(true)
    expect(w.find('code').exists()).toBe(false)
  })
})

describe('VoiceSelect', () => {
  it('muestra solo las voces del motor elegido y cambia la voz', async () => {
    const w = montar(VoiceSelect)
    const nombres = () => w.findAll('option').map((o) => o.text())
    expect(nombres()).toEqual(['Colombia · Gonzalo (H)', 'México · Dalia (M)'])
    useSettings().update({ engine: 'offline' })
    await nextTick()
    expect(nombres()).toEqual(['Dave (H, ES)', 'MLS 9972 (M, ES)'])
  })
  it('marca las voces locales sin instalar', async () => {
    ipc.enginesStatus.mockResolvedValueOnce(status({ models: { 'es_ES-davefx-medium': true, 'es_ES-mls_9972-low': false } }))
    await useCatalog().refresh()
    useSettings().update({ engine: 'offline' })
    const w = montar(VoiceSelect)
    expect(w.findAll('option').map((o) => o.text())).toContain('MLS 9972 (M, ES) · sin instalar')
  })
  it('elegir otra voz la guarda para ese motor', async () => {
    const w = montar(VoiceSelect)
    const select = w.find('select')
    const indice = w.findAll('option').findIndex((o) => o.text().startsWith('México'))
    select.element.selectedIndex = indice
    await select.trigger('change')
    expect(useSettings().values.onlineVoice).toBe('es-MX-DaliaNeural')
  })
})

describe('VoiceSelect con Kokoro', () => {
  it('desactiva las voces que no están descargadas y lo explica', async () => {
    useSettings().update({ engine: 'kokoro' })
    const w = montar(VoiceSelect)
    const [alex, dora] = w.findAll('option')
    expect(alex!.attributes('disabled')).toBeUndefined()
    expect(dora!.text()).toBe('Dora (M, ES) · no descargada')
    expect(dora!.attributes('disabled')).toBeDefined()
    expect(w.text()).toContain('La app no descarga')
  })
})

describe('CloneControls', () => {
  it('lista las referencias, sin dejar elegir las que no se leen, y pide permiso', async () => {
    const w = montar(CloneControls)
    const options = w.findAll('option').slice(0, 3)
    expect(options.map((o) => o.text())).toEqual(['ref_clean.wav · 00:25', 'ref.wav · 01:00', 'rota.wav · no se puede leer'])
    expect(options[2]!.attributes('disabled')).toBeDefined()
    expect(w.text()).toContain('con permiso')
  })
  it('cambia los parámetros y los restablece sin perder la referencia', async () => {
    const settings = useSettings()
    settings.updateClone({ reference: 'ref.wav' })
    const w = montar(CloneControls)
    const temperatura = w.findAll('input[type="range"]')[2]!
    expect(['min', 'max', 'step'].map((a) => temperatura.attributes(a))).toEqual(['0.3', '1.5', '0.05'])
    ;(temperatura.element as HTMLInputElement).value = '1.2'
    await temperatura.trigger('input')
    expect(settings.values.clone).toMatchObject({ temperature: 1.2, reference: 'ref.wav' })
    await w.findAll('button').find((b) => b.text().startsWith('Restablecer'))!.trigger('click')
    expect(settings.values.clone).toEqual({ ...SETTINGS.clone, reference: 'ref.wav' })
  })
  it('otro archivo lo elige Rust; cancelar no cambia nada', async () => {
    const w = montar(CloneControls)
    const elegir = () => w.findAll('button').find((b) => b.text().startsWith('Elegir otro'))!.trigger('click')
    await elegir()
    await flushPromises()
    expect(useSettings().values.clone.reference).toBe('ref_clean.wav')
    const propia = '/home/x/yo.wav'
    ipc.chooseReference.mockResolvedValueOnce({ ...SETTINGS, customReference: propia, clone: { ...SETTINGS.clone, reference: propia } })
    ipc.references.mockClear()
    await elegir()
    await flushPromises()
    expect(useSettings().values).toMatchObject({ customReference: propia, clone: { reference: propia } })
    expect(ipc.references).toHaveBeenCalled()
  })
})

describe('EnginePaths', () => {
  it('enseña las rutas y solo ofrece volver a la de por defecto si es propia', async () => {
    const w = montar(EnginePaths)
    expect(w.text()).toContain('/home/x/Chatterbox/refs')
    const reset = w.findAll('button').filter((b) => b.attributes('aria-label')?.startsWith('Usar la de'))
    expect(reset).toHaveLength(1)
    await reset[0]!.trigger('click')
    expect(ipc.resetEnginePath).toHaveBeenCalledWith('referencesDir')
  })
})

describe('StatusMessage', () => {
  it('cuenta la fase del modelo local', async () => {
    useSettings().update({ engine: 'chatterbox' })
    const synthesis = useSynthesis()
    synthesis.text = 'Hola'
    await synthesis.start()
    const w = montar(StatusMessage)
    const estado = async (event: SynthEvent) => {
      channel.send(event)
      await nextTick()
      return w.find('[role="status"]').text()
    }
    expect(w.text()).toContain('Generando…')
    expect(await estado({ type: 'progress', stage: 'loading', current: null, total: null })).toBe('Cargando Chatterbox (clonación)…')
    expect(await estado({ type: 'progress', stage: 'synthesizing', current: 1, total: 1 })).toBe('Generando…')
    expect(await estado({ type: 'progress', stage: 'synthesizing', current: 3, total: 4 })).toBe('Sintetizando la parte 3 de 4…')
    synthesis.cancel()
    await nextTick()
    expect(w.text()).toContain('Cancelando…')
  })
})

describe('RateControl', () => {
  it('con Piper está desactivado, a 100 % y explica por qué', async () => {
    const w = montar(RateControl)
    const rango = () => w.find('input[type="range"]')
    expect(rango().attributes('disabled')).toBeUndefined()
    expect(rango().attributes('aria-valuetext')).toBe('100 %')
    useSettings().update({ engine: 'offline', ratePercent: 150 })
    await nextTick()
    expect(rango().attributes('disabled')).toBeDefined()
    expect(rango().attributes('aria-valuetext')).toBe('100 %')
    expect(w.text()).toContain('velocidad normal')
  })
})

describe('GenerateButton', () => {
  it('pasa a «Cancelar» mientras trabaja y cancela', async () => {
    const w = montar(GenerateButton)
    const boton = () => w.find('button')
    expect(boton().text()).toMatch(/^Generar/)
    await boton().trigger('click', { detail: 1 })
    expect(w.emitted('generate')).toHaveLength(1)
    const synthesis = useSynthesis()
    synthesis.text = 'Hola'
    await synthesis.start()
    await nextTick()
    expect(boton().text()).toMatch(/^Cancelar/)
    expect(boton().attributes('aria-keyshortcuts')).toBe('Escape')
    await boton().trigger('click', { detail: 1 })
    expect(ipc.synthCancel).toHaveBeenCalledWith('1')
  })
  it('un doble clic no cancela lo que acaba de empezar', async () => {
    const w = montar(GenerateButton)
    const synthesis = useSynthesis()
    synthesis.text = 'Hola'
    await synthesis.start()
    await nextTick()
    await w.find('button').trigger('click', { detail: 2 })
    expect(ipc.synthCancel).not.toHaveBeenCalled()
  })
  it('desactivado con el motor no disponible, con el motivo visible', async () => {
    ipc.enginesStatus.mockResolvedValueOnce(
      status({ online: { available: false, version: null, error: { code: 'ENGINE_MISSING', message: 'Falta edge-tts', hint: null } } }),
    )
    await useCatalog().refresh()
    const w = montar(GenerateButton)
    expect(w.find('button').attributes('aria-disabled') ?? w.find('button').attributes('disabled')).toBeDefined()
    expect(w.text()).toContain('Falta edge-tts')
  })
})

describe('BarraReproduccion', () => {
  const props = { estado: 'playing', posicionMs: 12_000, duracionMs: 98_000 }
  it('la posición es un rango con tiempo legible y los botones tienen nombre', () => {
    const w = montar(BarraReproduccion, props)
    const rango = w.find('input[type="range"]')
    expect(rango.attributes('aria-valuetext')).toBe('12 segundos de 1 minuto y 38 segundos')
    expect(w.findAll('button').map((b) => b.attributes('aria-label'))).toEqual(['Pausar (Ctrl+P)', 'Detener'])
    expect(w.find('[aria-live]').exists()).toBe(false)
    expect(w.text()).toContain('00:12 / 01:38')
  })
  it('las flechas saltan 5 s y Re Pág 15 s, sin salirse', async () => {
    const w = montar(BarraReproduccion, props)
    const rango = w.find('input[type="range"]')
    await rango.trigger('keydown', { key: 'ArrowRight' })
    await rango.trigger('keydown', { key: 'PageDown' })
    await w.setProps({ posicionMs: 96_000 })
    await rango.trigger('keydown', { key: 'PageUp' })
    expect(w.emitted('saltar')).toEqual([[17_000], [0], [98_000]])
  })
  it('arrastrar no salta hasta soltar', async () => {
    const w = montar(BarraReproduccion, props)
    const rango = w.find('input[type="range"]')
    ;(rango.element as HTMLInputElement).value = '40000'
    await rango.trigger('input')
    expect(w.emitted('saltar')).toBeUndefined()
    expect(w.text()).toContain('00:40')
    await rango.trigger('change')
    expect(w.emitted('saltar')).toEqual([[40_000]])
  })
  it('desactivada sin audio', () => {
    const w = montar(BarraReproduccion, { ...props, estado: 'stopped', desactivada: true })
    expect(w.find('input[type="range"]').attributes('disabled')).toBeDefined()
  })
})

describe('estados de carga, vacío y error', () => {
  it('sin respuesta de Rust avisa de forma fija y «Reintentar» vuelve a preguntar', async () => {
    ipc.enginesStatus.mockRejectedValueOnce({ code: 'IO', message: 'No contesta', hint: null })
    await useCatalog().refresh()
    const w = montar(CatalogNotice)
    expect(w.text()).toContain('No se pudo comprobar qué motores hay')
    await w.findAll('button').find((b) => b.text().includes('Reintentar'))!.trigger('click')
    await flushPromises()
    expect(useCatalog().statusError).toBeNull()
    expect(w.text()).toBe('')
  })
  it('mientras llegan las voces enseña un hueco y no un selector vacío', async () => {
    useCatalog().$patch({ voices: [] })
    let soltar: () => void = () => {}
    ipc.voices.mockImplementationOnce(() => new Promise((r) => (soltar = () => r([]))))
    const carga = useCatalog().retry()
    const w = montar(VoiceSelect)
    await nextTick()
    expect(w.find('[aria-busy="true"]').exists()).toBe(true)
    expect(w.find('select').exists()).toBe(false)
    soltar()
    await carga
    await nextTick()
    expect(w.find('select').attributes('disabled')).toBeDefined()
  })
  it('sin audios de referencia explica qué hacer', async () => {
    ipc.references.mockResolvedValueOnce([])
    await useCatalog().refresh()
    expect(montar(CloneControls).text()).toContain('No hay audios de referencia')
  })
  it('un fallo pasajero de la síntesis ofrece reintentar', async () => {
    useSynthesis().text = 'Hola'
    ipc.synthStart.mockRejectedValueOnce({ code: 'ENGINE_FAILED', message: 'Falló el motor', hint: null })
    await useSynthesis().start()
    expect(useMessages().current).toMatchObject({ kind: 'error', retry: true })
    expect(montar(StatusMessage).text()).toContain('Reintentar')
  })
})
