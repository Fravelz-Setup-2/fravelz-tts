<script setup lang="ts">
import { SelectorTema, TarjetaBase, useAtajos } from '@fravelz/vue'
import { useEventoTauri } from '@fravelz/vue/tauri'
import { nextTick, onBeforeUnmount, onMounted, useTemplateRef } from 'vue'
import CatalogNotice from './components/CatalogNotice.vue'
import CloneControls from './components/CloneControls.vue'
import EnginePaths from './components/EnginePaths.vue'
import EngineSelector from './components/EngineSelector.vue'
import GenerateButton from './components/GenerateButton.vue'
import PlayerBar from './components/PlayerBar.vue'
import RateControl from './components/RateControl.vue'
import ScriptEditor from './components/ScriptEditor.vue'
import StatusMessage from './components/StatusMessage.vue'
import VoiceSelect from './components/VoiceSelect.vue'
import { useTheme } from './composables/useTheme'
import { IconWave } from './icons'
import type { AppError, PlaybackState, Position } from './lib/types'
import { useCatalog } from './stores/catalog'
import { useMessages } from './stores/messages'
import { usePlayer } from './stores/player'
import { useSettings } from './stores/settings'
import { useSynthesis } from './stores/synthesis'

const catalog = useCatalog()
const messages = useMessages()
const player = usePlayer()
const settings = useSettings()
const synthesis = useSynthesis()
const editor = useTemplateRef('editor')

useTheme()
void useEventoTauri<PlaybackState>('audio://state', player.onState)
void useEventoTauri<Position>('audio://position', player.onPosition)
void useEventoTauri<AppError>('audio://error', (error) => messages.showError(error))
void catalog.load()

async function generate() {
  void synthesis.start()
  if (!synthesis.textError) return
  await nextTick()
  editor.value?.focus()
}

// Ctrl+Espacio, el del plan, es aquí el interruptor del método de entrada (fcitx5).
useAtajos({
  'ctrl+enter': generate,
  escape: synthesis.cancel,
  'ctrl+p': player.toggle,
  'ctrl+s': player.saveAs,
})

// Al volver de la terminal se comprueba si ya está instalado lo que faltaba.
const recheck = () => (catalog.incomplete || synthesis.problem) && void catalog.refresh()
onMounted(() => {
  window.addEventListener('focus', recheck)
  editor.value?.focus()
})
onBeforeUnmount(() => window.removeEventListener('focus', recheck))
</script>

<template>
  <div class="flex h-full flex-col">
    <header class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2 px-4 pt-3 medio:px-5">
      <h1 class="flex items-center gap-2 font-marca text-20 font-titulo">
        <IconWave width="24" height="24" class="shrink-0 text-acento" />Fravelz TTS
      </h1>
      <SelectorTema solo-iconos />
    </header>

    <!-- Estrecha: una columna que se desplaza, con «Generar» siempre a la vista.
         Ancha: guion a la izquierda y ajustes a la derecha, que se desplazan
         por su cuenta sobre «Generar». -->
    <main
      class="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto p-4 medio:px-5 lateral:grid lateral:grid-cols-[minmax(0,1fr)_340px] lateral:grid-rows-[minmax(240px,1fr)_auto] lateral:gap-x-5"
    >
      <ScriptEditor ref="editor" class="shrink-0 grow" />
      <TarjetaBase titulo="Ajustes de voz" class="shrink-0 lateral:max-h-full lateral:self-start lateral:overflow-y-auto">
        <div class="grid gap-4 medio:grid-cols-2 medio:gap-x-5 lateral:grid-cols-1">
          <CatalogNotice class="medio:col-span-2 lateral:col-span-1" />
          <EngineSelector />
          <div class="flex min-w-0 flex-col gap-4">
            <CloneControls v-if="settings.values.engine === 'chatterbox'" />
            <VoiceSelect v-else />
            <RateControl />
            <EnginePaths />
          </div>
        </div>
      </TarjetaBase>
      <div class="barra-generar flex shrink-0 flex-col gap-2 lateral:contents">
        <StatusMessage class="lateral:row-start-2" />
        <GenerateButton class="lateral:col-start-2 lateral:row-start-2 lateral:self-start" @generate="generate" />
      </div>
    </main>

    <PlayerBar />
  </div>
</template>
