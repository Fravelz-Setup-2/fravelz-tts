<script setup lang="ts">
import { CampoTexto } from '@fravelz/vue'
import { computed, useTemplateRef, watch } from 'vue'
import { countWords } from '../lib/format'
import { useSynthesis } from '../stores/synthesis'

const synthesis = useSynthesis()
const field = useTemplateRef('field')
const number = new Intl.NumberFormat('es')
const count = computed(() => {
  const words = countWords(synthesis.text)
  const letters = [...synthesis.text].length
  return `${number.format(words)} ${words === 1 ? 'palabra' : 'palabras'} · ${number.format(letters)} ${letters === 1 ? 'carácter' : 'caracteres'}`
})
watch(
  () => synthesis.text,
  () => (synthesis.textError = undefined),
)
defineExpose({ focus: () => field.value?.enfocar() })
</script>

<template>
  <!-- El campo del kit, estirado para que el guion ocupe todo el hueco. -->
  <CampoTexto
    ref="field"
    v-model="synthesis.text"
    etiqueta="Guion"
    multilinea
    placeholder="Pega aquí el guion…"
    :ayuda="count"
    :error="synthesis.textError"
    spellcheck="true"
    class="[&_textarea]:min-h-[160px] [&_textarea]:flex-1 [&_textarea]:resize-none [&_textarea]:p-4"
  />
</template>
