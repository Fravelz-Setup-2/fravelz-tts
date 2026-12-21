<script setup lang="ts">
import { BotonBase } from '@fravelz/vue'
import { useSynthesis } from '../stores/synthesis'

defineEmits<{ generate: [] }>()
const synthesis = useSynthesis()

/** Es el mismo botón: un doble clic o Entrar mantenido no debe cancelar lo que acaba de empezar. */
const ignoreRepeat = (e: KeyboardEvent) => e.repeat && e.preventDefault()
</script>

<template>
  <div class="flex flex-col gap-2">
    <BotonBase
      :variante="synthesis.running ? 'secundario' : 'principal'"
      class="w-full"
      :desactivado="!synthesis.running && !!synthesis.problem"
      :motivo="synthesis.problem?.message"
      :cargando="synthesis.cancelling"
      texto-cargando="Cancelando…"
      :aria-keyshortcuts="synthesis.running ? 'Escape' : 'Control+Enter'"
      @keydown.enter="ignoreRepeat"
      @click="$event.detail > 1 || (synthesis.running ? synthesis.cancel() : $emit('generate'))"
    >
      {{ synthesis.running ? 'Cancelar' : 'Generar' }}
    </BotonBase>
    <p class="hidden text-12 text-texto-tenue lateral:block">
      <kbd class="cifras">Ctrl+Enter</kbd> genera y <kbd class="cifras">Esc</kbd> cancela
    </p>
  </div>
</template>
