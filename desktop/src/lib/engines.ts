import type { EngineKind, PathKey } from './types'

interface EngineInfo {
  kind: EngineKind
  name: string
  /** Si usa la red y cuánto tarda, para compararlos de un vistazo. */
  tags: string
  detail: string
  /** Por qué no se puede cambiar la velocidad, si no se puede. */
  fixedRate?: string
}

/** En el orden en que se ofrecen. Los tiempos son los medidos en la CPU de este equipo. */
export const ENGINES: readonly EngineInfo[] = [
  {
    kind: 'online',
    name: 'edge-tts',
    tags: 'En línea · rápido',
    detail: 'Voces neuronales. El guion se envía a un servicio de Microsoft. Crea un MP3.',
  },
  {
    kind: 'offline',
    name: 'Piper',
    tags: 'Sin red · muy rápido',
    detail: 'Voces sencillas para borradores. Trabaja en este equipo. Crea un WAV.',
    fixedRate: 'Las voces de Piper usan siempre su velocidad normal',
  },
  {
    kind: 'kokoro',
    name: 'Kokoro-82M',
    tags: 'Sin red · rápido',
    detail: 'Voces naturales fijas. Trabaja en este equipo y crea un WAV.',
  },
  {
    kind: 'chatterbox',
    name: 'Chatterbox (clonación)',
    tags: 'Sin red · lento',
    detail:
      'Imita la voz de un audio. Es lento en la CPU: puede tardar varios minutos y usa unos 7 GB de memoria.',
    fixedRate: 'Chatterbox sigue el ritmo de la referencia',
  },
  {
    kind: 'melo',
    name: 'MeloTTS',
    tags: 'Sin red',
    detail: 'Voz en español. Trabaja en este equipo. Crea un WAV.',
  },
]

export const engineInfo = (kind: EngineKind) => ENGINES.find((engine) => engine.kind === kind)!

export const PATH_NAMES: Record<PathKey, string> = {
  kokoroPython: 'Entorno de Kokoro',
  chatterboxPython: 'Entorno de Chatterbox',
  meloPython: 'Entorno de MeloTTS',
  referencesDir: 'Audios de referencia',
  hfCache: 'Modelos de Hugging Face',
}

/** Los que Chatterbox lee sin paquetes adicionales. La lista de Rust es la misma. */
export const CLONE_LANGUAGES = [
  ['es', 'Español'],
  ['en', 'Inglés'],
  ['pt', 'Portugués'],
  ['fr', 'Francés'],
  ['it', 'Italiano'],
  ['de', 'Alemán'],
  ['nl', 'Neerlandés'],
  ['pl', 'Polaco'],
  ['sv', 'Sueco'],
  ['da', 'Danés'],
  ['no', 'Noruego'],
  ['fi', 'Finés'],
  ['tr', 'Turco'],
  ['el', 'Griego'],
] as const
