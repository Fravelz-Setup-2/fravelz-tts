import type { Page } from '@playwright/test'
import type { AppError, EnginesStatus, Settings, SynthEvent } from '../../src/lib/types'

export interface FakeOptions {
  settings?: Partial<Settings>
  status?: Partial<EnginesStatus>
}

/** Mandos que la prueba usa para hacer de Rust. */
export interface Fake {
  calls: { cmd: string; args: Record<string, unknown> }[]
  /** Comando → error con el que rechaza, o valor que devuelve. */
  rejects: Record<string, AppError>
  returns: Record<string, unknown>
  synth: (event: SynthEvent) => void
  emit: (event: string, payload: unknown) => void
}
declare global {
  interface Window {
    fake: Fake
  }
}

const VOICES = [
  ['es-CO-GonzaloNeural', 'Colombia · Gonzalo (H)', 'H'],
  ['es-CO-SalomeNeural', 'Colombia · Salomé (M)', 'M'],
  ['es-MX-JorgeNeural', 'México · Jorge (H)', 'H'],
  ['es-MX-DaliaNeural', 'México · Dalia (M)', 'M'],
  ['es-AR-TomasNeural', 'Argentina · Tomás (H)', 'H'],
  ['es-AR-ElenaNeural', 'Argentina · Elena (M)', 'M'],
  ['es-US-AlonsoNeural', 'EE.UU. · Alonso (H)', 'H'],
  ['es-US-PalomaNeural', 'EE.UU. · Paloma (M)', 'M'],
  ['piper-davefx', 'Offline · Dave (H, ES)', 'H', 'es_ES-davefx-medium'],
  ['piper-mls9972', 'Offline · MLS 9972 (M, ES)', 'M', 'es_ES-mls_9972-low'],
].map(([id, label, gender, piperModel]) => ({
  id,
  label,
  gender,
  engine: piperModel ? 'offline' : 'online',
  piperModel: (piperModel ?? null) as string | null,
  kokoroVoice: null as string | null,
}))
VOICES.push(
  ...['Alex (H, ES)/em_alex', 'Dora (M, ES)/ef_dora', 'Santa (H, ES)/em_santa'].map((voice) => {
    const [label, kokoroVoice] = voice.split('/') as [string, string]
    return { id: `kokoro-${kokoroVoice}`, label, gender: 'H', engine: 'kokoro', piperModel: null, kokoroVoice }
  }),
  { id: 'chatterbox-clon', label: 'Clonada de la referencia', gender: '', engine: 'chatterbox', piperModel: null, kokoroVoice: null },
  { id: 'melo-es', label: 'Español (ES)', gender: '', engine: 'melo', piperModel: null, kokoroVoice: null },
)
const REFERENCES = [
  { id: 'ref_clean.wav', name: 'ref_clean.wav', durationMs: 25_000 },
  { id: 'ref.wav', name: 'ref.wav', durationMs: 60_210 },
]

const SETTINGS: Settings = {
  theme: 'sistema',
  engine: 'online',
  ratePercent: 100,
  onlineVoice: 'es-CO-GonzaloNeural',
  offlineVoice: 'piper-davefx',
  kokoroVoice: 'kokoro-em_alex',
  clone: { reference: 'ref_clean.wav', exaggeration: 0.55, cfgWeight: 0.4, temperature: 0.75, language: 'es' },
  edgeCliPath: null,
  enginePaths: { kokoroPython: null, chatterboxPython: null, meloPython: null, referencesDir: null, hfCache: null },
  customReference: null,
}
const STATUS: EnginesStatus = {
  online: { available: true, version: '7.3.1', error: null },
  offline: { available: true, version: null, error: null },
  kokoro: { available: true, version: '0.9.4', error: null },
  chatterbox: { available: true, version: '0.1.7', error: null },
  melo: {
    available: false,
    version: null,
    error: {
      code: 'ENGINE_MISSING',
      message: 'Falta el paquete melo en un entorno local; los pesos sí están en caché',
      hint: 'Cuando exista ese entorno, elígelo en «Rutas de los motores…»',
    },
  },
  models: { 'es_ES-davefx-medium': true, 'es_ES-mls_9972-low': true },
  modelsHint: 'Ejecuta: bash scripts/install-voices.sh',
  missingVoices: Object.fromEntries(
    ['ef_dora', 'em_santa'].map((voice) => [
      `kokoro-${voice}`,
      {
        code: 'MODEL_MISSING' as const,
        message: 'Esta voz no está descargada',
        hint: `Falta ${voice}.pt en la caché y la app no lo descarga`,
      },
    ]),
  ),
  paths: [
    { key: 'kokoroPython', path: '/home/x/palitos-studio/voice/.venv-kokoro/bin/python', custom: false, error: null },
    { key: 'chatterboxPython', path: '/home/x/Chatterbox/.venv/bin/python', custom: false, error: null },
    {
      key: 'meloPython',
      path: '/home/x/MeloTTS/.venv/bin/python',
      custom: false,
      error: { code: 'PATH_INVALID', message: 'No hay un entorno de Python en /home/x/MeloTTS', hint: null },
    },
    { key: 'referencesDir', path: '/home/x/Chatterbox/refs', custom: true, error: null },
    { key: 'hfCache', path: '/home/x/.cache/huggingface/hub', custom: false, error: null },
  ],
}

/** Pone un `__TAURI_INTERNALS__` falso antes de cargar la app. El código de la
 *  app y el de @tauri-apps/api son los reales. */
export async function install(page: Page, options: FakeOptions = {}) {
  const data = {
    voices: VOICES,
    references: REFERENCES,
    settings: { ...SETTINGS, ...options.settings },
    status: { ...STATUS, ...options.status },
  }
  await page.addInitScript((data: { voices: unknown; references: unknown; settings: Settings; status: EnginesStatus }) => {
    type Callback = (data: unknown) => void
    const callbacks = new Map<number, Callback>()
    const listeners = new Map<string, number[]>()
    let next = 1
    let jobs = 0
    let channel = { id: 0, index: 0 }

    const fake: Window['fake'] = {
      calls: [],
      rejects: {},
      returns: { output_save_as: '/tmp/copia.mp3' },
      synth: (message) => callbacks.get(channel.id)?.({ index: channel.index++, message }),
      emit: (event, payload) => listeners.get(event)?.forEach((id) => callbacks.get(id)?.({ event, id, payload })),
    }
    const commands: Record<string, (args: Record<string, unknown>) => unknown> = {
      voices_list: () => data.voices,
      engines_status: () => data.status,
      references_list: () => data.references,
      settings_get: () => data.settings,
      settings_set: (args) => args.settings,
      synth_start: (args) => {
        channel = { id: (args.events as { id: number }).id, index: 0 }
        const jobId = String(++jobs)
        fake.synth({ type: 'started', jobId })
        return jobId
      },
      synth_cancel: () => setTimeout(() => fake.synth({ type: 'cancelled' })),
      audio_play: () => fake.emit('audio://state', 'playing'),
      audio_resume: () => fake.emit('audio://state', 'playing'),
      audio_pause: () => fake.emit('audio://state', 'paused'),
      audio_stop: () => fake.emit('audio://state', 'stopped'),
      'plugin:event|listen': ({ event, handler }) => {
        listeners.set(event as string, [...(listeners.get(event as string) ?? []), handler as number])
        return handler
      },
    }
    const internals = {
      transformCallback: (callback: Callback) => {
        callbacks.set(next, callback)
        return next++
      },
      unregisterCallback: (id: number) => callbacks.delete(id),
      invoke: async (cmd: string, args: Record<string, unknown> = {}) => {
        if (!cmd.startsWith('plugin:')) fake.calls.push({ cmd, args: JSON.parse(JSON.stringify(args)) })
        if (fake.rejects[cmd]) throw fake.rejects[cmd]
        if (cmd in fake.returns) return fake.returns[cmd]
        return commands[cmd]?.(args) ?? null
      },
    }
    Object.assign(window, { fake, isTauri: true, __TAURI_INTERNALS__: internals })
  }, data)
}

export const synth = (page: Page, event: SynthEvent) => page.evaluate((e) => window.fake.synth(e), event)
export const emit = (page: Page, event: string, payload: unknown) =>
  page.evaluate(([e, p]) => window.fake.emit(e as string, p), [event, payload] as const)
export const reject = (page: Page, cmd: string, error: AppError) =>
  page.evaluate(([c, e]) => void (window.fake.rejects[c] = e), [cmd, error] as const)
/** Argumentos de cada llamada a un comando. */
export const calls = (page: Page, cmd: string) =>
  page.evaluate((c) => window.fake.calls.filter((x) => x.cmd === c).map((x) => x.args), cmd)

/** Guion escrito y audio generado y sonando. */
export async function withAudio(page: Page, name = '20261216-101500-hola-mundo.mp3') {
  await page.getByLabel('Guion').fill('Hola mundo. Esto es una prueba.')
  await page.getByRole('button', { name: 'Generar' }).click()
  await synth(page, { type: 'finished', outputId: '1', name, durationMs: 98_000 })
  await emit(page, 'audio://state', 'playing')
  await emit(page, 'audio://position', { positionMs: 12_000, durationMs: 98_000 })
}
