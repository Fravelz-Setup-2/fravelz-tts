<script setup lang="ts">
import { AvisoEstado } from '@fravelz/vue'
import { IconoExito, IconoInfo } from '@fravelz/vue/iconos'
import { computed, onScopeDispose, ref, watch } from 'vue'
import { engineInfo } from '../lib/engines'
import { clock } from '../lib/format'
import { useMessages } from '../stores/messages'
import { useSynthesis } from '../stores/synthesis'

const messages = useMessages()
const synthesis = useSynthesis()
const message = computed(() => (synthesis.running ? null : messages.current))

const working = computed(() => {
  if (synthesis.cancelling) return 'Cancelando…'
  const { progress, job } = synthesis
  if (progress?.stage === 'loading') return `Cargando ${engineInfo(job!.engine).name}…`
  if (progress?.stage === 'saving') return 'Guardando el audio…'
  return progress && progress.total! > 1 ? `Sintetizando la parte ${progress.current} de ${progress.total}…` : 'Generando…'
})

const now = ref(0)
let timer = 0
watch(
  () => synthesis.job,
  (job) => {
    clearInterval(timer)
    now.value = Date.now()
    if (job) timer = window.setInterval(() => (now.value = Date.now()), 250)
  },
)
onScopeDispose(() => clearInterval(timer))
const elapsed = computed(() => (synthesis.job ? Math.max(now.value - synthesis.job.startedAt, 0) : 0))
</script>

<template>
  <div class="min-w-0">
    <AvisoEstado
      v-if="messages.current?.kind === 'error'"
      :key="messages.current.title"
      tipo="error"
      :titulo="messages.current.title"
      :accion="synthesis.running ? undefined : messages.current.offerLocal ? 'Generar con el motor local' : messages.current.retry ? 'Reintentar' : undefined"
      class="mb-2"
      @accion="messages.current.offerLocal ? synthesis.startWithLocal() : synthesis.start()"
      @cerrar="messages.clear()"
    >
      {{ messages.current.detail }}
    </AvisoEstado>
    <div class="flex min-h-control-minimo flex-wrap items-center text-14 text-texto-suave">
      <!-- Siempre presente, para que el lector anuncie cada cambio. El reloj va
           fuera: contar segundos en voz alta no ayuda. -->
      <p role="status" class="flex min-w-0 items-center gap-2 wrap-anywhere">
        <template v-if="synthesis.running">
          <span class="fv-girando shrink-0 text-acento" aria-hidden="true" />
          <span>{{ working }}</span>
        </template>
        <template v-else-if="message && message.kind !== 'error'">
          <IconoExito v-if="message.kind === 'success'" class="shrink-0 text-exito" />
          <IconoInfo v-else class="shrink-0 text-acento" />
          <span><span class="text-texto">{{ message.title }}</span><template v-if="message.detail"> · {{ message.detail }}</template></span>
        </template>
      </p>
      <span v-if="synthesis.running" role="timer" aria-label="Tiempo transcurrido" class="cifras ml-3">{{ clock(elapsed) }}</span>
      <p v-else-if="!message">Los audios se guardan en <span class="text-texto">~/Videos/recursos/tts</span></p>
    </div>
  </div>
</template>
