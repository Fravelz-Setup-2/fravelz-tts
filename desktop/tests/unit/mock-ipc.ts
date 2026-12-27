import { vi } from 'vitest'
import type { EnginesStatus, PathKey, Reference, Settings, SynthEvent, Voice } from '../../src/lib/types'

export const VOICES: Voice[] = [
  { id: 'es-CO-GonzaloNeural', label: 'Colombia · Gonzalo (H)', gender: 'H', engine: 'online', piperModel: null },
  { id: 'es-MX-DaliaNeural', label: 'México · Dalia (M)', gender: 'M', engine: 'online', piperModel: null },
  { id: 'piper-davefx', label: 'Offline · Dave (H, ES)', gender: 'H', engine: 'offline', piperModel: 'es_ES-davefx-medium' },
  { id: 'piper-mls9972', label: 'Offline · MLS 9972 (M, ES)', gender: 'M', engine: 'offline', piperModel: 'es_ES-mls_9972-low' },
  { id: 'kokoro-em_alex', label: 'Alex (H, ES)', gender: 'H', engine: 'kokoro', piperModel: null, kokoroVoice: 'em_alex' },
  { id: 'kokoro-ef_dora', label: 'Dora (M, ES)', gender: 'M', engine: 'kokoro', piperModel: null, kokoroVoice: 'ef_dora' },
  { id: 'chatterbox-clon', label: 'Clonada de la referencia', gender: '', engine: 'chatterbox', piperModel: null },
  { id: 'melo-es', label: 'Español (ES)', gender: '', engine: 'melo', piperModel: null },
].map((voice) => ({ kokoroVoice: null, ...voice }) as Voice)

export const REFERENCES: Reference[] = [
  { id: 'ref_clean.wav', name: 'ref_clean.wav', durationMs: 25_000 },
  { id: 'ref.wav', name: 'ref.wav', durationMs: 60_000 },
  { id: 'rota.wav', name: 'rota.wav', durationMs: null },
]

export const SETTINGS: Settings = {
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

export const status = (patch: Partial<EnginesStatus> = {}): EnginesStatus => ({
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
  ...patch,
})

/** Último canal abierto por `synth_start`: la prueba hace de Rust. */
export const channel: { send: (event: SynthEvent) => void } = { send: () => {} }

export const ipc = {
  voices: vi.fn(async () => VOICES),
  enginesStatus: vi.fn(async () => status()),
  synthStart: vi.fn(async (_input: unknown, onEvent: (e: SynthEvent) => void) => {
    channel.send = onEvent
    return '1'
  }),
  synthCancel: vi.fn(async (_id: string) => {}),
  audioPlay: vi.fn(async (_id: string) => {}),
  audioPause: vi.fn(async () => {}),
  audioResume: vi.fn(async () => {}),
  audioStop: vi.fn(async () => {}),
  audioSeek: vi.fn(async (_ms: number) => {}),
  saveAs: vi.fn(async (_id: string): Promise<string | null> => '/tmp/copia.mp3'),
  openFolder: vi.fn(async () => {}),
  settings: vi.fn(async () => ({ ...SETTINGS })),
  saveSettings: vi.fn(async (s: Settings) => s),
  rememberTheme: vi.fn(async (_theme: 'claro' | 'oscuro') => {}),
  references: vi.fn(async () => REFERENCES),
  chooseReference: vi.fn(async (): Promise<Settings | null> => null),
  chooseEnginePath: vi.fn(async (_key: PathKey): Promise<Settings | null> => null),
  resetEnginePath: vi.fn(async (_key: PathKey) => ({ ...SETTINGS })),
}
