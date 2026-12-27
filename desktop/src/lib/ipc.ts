import { Channel, invoke } from '@tauri-apps/api/core'
import type { AppError, EnginesStatus, PathKey, Reference, Settings, SynthEvent, SynthInput, Voice } from './types'

/** Única puerta a Rust. Todas las promesas rechazan con un `AppError`. */
async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args)
  } catch (error) {
    throw toAppError(error)
  }
}

export function toAppError(error: unknown): AppError {
  if (typeof error === 'object' && error !== null && 'code' in error && 'message' in error) return error as AppError
  const message = error instanceof Error ? error.message : String(error)
  return { code: 'IO', message, hint: null }
}

export const ipc = {
  voices: () => call<Voice[]>('voices_list'),
  enginesStatus: () => call<EnginesStatus>('engines_status'),
  synthStart(input: SynthInput, onEvent: (event: SynthEvent) => void) {
    return call<string>('synth_start', { input, events: new Channel<SynthEvent>(onEvent) })
  },
  synthCancel: (jobId: string) => call<void>('synth_cancel', { jobId }),
  audioPlay: (outputId: string) => call<void>('audio_play', { outputId }),
  audioPause: () => call<void>('audio_pause'),
  audioResume: () => call<void>('audio_resume'),
  audioStop: () => call<void>('audio_stop'),
  audioSeek: (positionMs: number) => call<void>('audio_seek', { positionMs }),
  saveAs: (outputId: string) => call<string | null>('output_save_as', { outputId }),
  openFolder: () => call<void>('output_open_folder'),
  settings: () => call<Settings>('settings_get'),
  saveSettings: (settings: Settings) => call<Settings>('settings_set', { settings }),
  rememberTheme: (theme: 'claro' | 'oscuro') => call<void>('theme_visible', { theme }),
  references: () => call<Reference[]>('references_list'),
  // Rust abre el diálogo y valida: la ventana nunca envía una ruta. `null` si se cancela.
  chooseReference: () => call<Settings | null>('reference_choose'),
  chooseEnginePath: (key: PathKey) => call<Settings | null>('engine_path_choose', { key }),
  resetEnginePath: (key: PathKey) => call<Settings>('engine_path_reset', { key }),
}
