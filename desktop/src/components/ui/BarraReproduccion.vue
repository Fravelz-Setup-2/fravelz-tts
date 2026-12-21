<script setup lang="ts">
import { BotonIcono } from '@fravelz/vue'
import { IconoIniciar, IconoPausa } from '@fravelz/vue/iconos'
import { computed, ref } from 'vue'
import { IconStop } from '../../icons'
import { clock, spokenTime } from '../../lib/format'
import type { PlaybackState } from '../../lib/types'
import ControlRango from './ControlRango.vue'

/** Candidata al kit (índice, 3.6). El slot es el nombre del audio. */
const props = defineProps<{
  estado: PlaybackState
  posicionMs: number
  duracionMs: number
  desactivada?: boolean
}>()
const emit = defineEmits<{ alternar: []; parar: []; saltar: [ms: number] }>()

/** Mientras se arrastra, la posición que llega no mueve el control. */
const previa = ref<number | null>(null)
const posicion = computed(() => Math.min(previa.value ?? props.posicionMs, props.duracionMs))
const suena = computed(() => props.estado === 'playing')

function confirmar(ms: number) {
  previa.value = null
  emit('saltar', ms)
}

const SALTOS: Record<string, number> = {
  ArrowLeft: -5000, ArrowDown: -5000, ArrowRight: 5000, ArrowUp: 5000, PageDown: -15000, PageUp: 15000,
}
/** Con el paso del ratón, de un milisegundo, una flecha apenas se notaría. */
function alPulsar(e: KeyboardEvent) {
  const salto = SALTOS[e.key]
  if (!salto || e.ctrlKey || e.altKey || e.metaKey) return
  e.preventDefault()
  confirmar(Math.min(Math.max(posicion.value + salto, 0), props.duracionMs))
}
</script>

<template>
  <div class="flex min-w-0 items-center gap-2 medio:gap-3">
    <BotonIcono
      :etiqueta="suena ? 'Pausar (Ctrl+P)' : 'Reproducir (Ctrl+P)'"
      :icono="suena ? IconoPausa : IconoIniciar"
      variante="secundario"
      :desactivado="desactivada"
      @click="emit('alternar')"
    />
    <BotonIcono etiqueta="Detener" :icono="IconStop" :desactivado="desactivada" @click="emit('parar')" />
    <div class="min-w-0 flex-1">
      <div class="flex items-baseline justify-between gap-3 text-12 text-texto-suave">
        <span class="min-w-0 truncate"><slot /></span>
        <span class="cifras shrink-0">{{ clock(posicion) }} / {{ clock(duracionMs) }}</span>
      </div>
      <ControlRango
        :model-value="posicion"
        etiqueta="Posición"
        etiqueta-oculta
        :max="Math.max(duracionMs, 1)"
        :texto-valor="`${spokenTime(posicion)} de ${spokenTime(duracionMs)}`"
        :desactivado="desactivada"
        @update:model-value="previa = $event"
        @confirmar="confirmar"
        @keydown="alPulsar"
      />
    </div>
  </div>
</template>
