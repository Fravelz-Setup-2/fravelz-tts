// Contrato con Rust (src-tauri/src). Si cambia allí, cambia aquí.

/** `online` es edge-tts y `offline`, Piper: son los nombres con que se guardaron. */
export type EngineKind = 'online' | 'offline' | 'kokoro' | 'chatterbox' | 'melo'

export interface Voice {
  id: string
  label: string
  /** Vacío si depende de la referencia. */
  gender: 'H' | 'M' | ''
  engine: EngineKind
  piperModel: string | null
  kokoroVoice: string | null
}

export type ErrorCode =
  | 'EMPTY_TEXT'
  | 'VOICE_UNKNOWN'
  | 'ENGINE_MISSING'
  | 'MODEL_MISSING'
  | 'ENGINE_FAILED'
  | 'NETWORK'
  | 'EDGE_REJECTED'
  | 'TIMEOUT'
  | 'CANCELLED'
  | 'BUSY'
  | 'OUTPUT_UNKNOWN'
  | 'AUDIO_DEVICE'
  | 'REFERENCE_MISSING'
  | 'OUT_OF_MEMORY'
  | 'PATH_INVALID'
  | 'IO'

export interface AppError {
  code: ErrorCode
  message: string
  hint: string | null
}

export interface EngineStatus {
  available: boolean
  version: string | null
  error: AppError | null
}

export type PathKey = 'kokoroPython' | 'chatterboxPython' | 'meloPython' | 'referencesDir' | 'hfCache'

export interface PathStatus {
  key: PathKey
  path: string
  /** Si la eligió el usuario. */
  custom: boolean
  error: AppError | null
}

/** Audio que Chatterbox puede imitar. */
export interface Reference {
  id: string
  name: string
  /** `null` si no se puede leer. */
  durationMs: number | null
}

export interface EnginesStatus extends Record<EngineKind, EngineStatus> {
  /** Modelo de Piper → si está instalado. */
  models: Record<string, boolean>
  modelsHint: string
  /** Voz de Kokoro que no se puede usar → motivo. */
  missingVoices: Record<string, AppError>
  paths: PathStatus[]
}

export interface CloneOptions {
  /** `id` de una `Reference`. */
  reference: string
  exaggeration: number
  cfgWeight: number
  temperature: number
  language: string
}

export interface SynthInput {
  text: string
  voiceId: string
  ratePercent: number
  /** Solo con Chatterbox. */
  clone?: CloneOptions
}

export interface Progress {
  stage: 'loading' | 'synthesizing' | 'saving'
  current: number | null
  total: number | null
}

export interface Output {
  outputId: string
  name: string
  durationMs: number
}

export type SynthEvent =
  | { type: 'started'; jobId: string }
  | ({ type: 'progress' } & Progress)
  | ({ type: 'finished' } & Output)
  | { type: 'failed'; error: AppError }
  | { type: 'cancelled' }

export type PlaybackState = 'playing' | 'paused' | 'stopped' | 'ended'

export interface Position {
  positionMs: number
  durationMs: number
}

export interface Settings {
  theme: 'sistema' | 'claro' | 'oscuro'
  engine: EngineKind
  ratePercent: number
  onlineVoice: string
  offlineVoice: string
  kokoroVoice: string
  clone: CloneOptions
  /** Solo lectura, hasta el final: Rust ignora lo que llegue de la ventana. */
  edgeCliPath: string | null
  enginePaths: Record<PathKey, string | null>
  customReference: string | null
}
