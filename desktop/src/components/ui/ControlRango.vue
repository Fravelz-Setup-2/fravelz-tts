<script setup lang="ts">
import { computed, useId } from 'vue'

/** Candidato al kit (índice, 3.6): mismas props, sin nada propio de esta app. */
defineOptions({ inheritAttrs: false })
const props = withDefaults(
  defineProps<{
    etiqueta: string
    /** El nombre queda solo para lectores de pantalla y no se ve el valor. */
    etiquetaOculta?: boolean
    min?: number
    max?: number
    paso?: number
    /** Valor legible, como «100 %». */
    textoValor: string
    desactivado?: boolean
    motivo?: string
  }>(),
  { min: 0, max: 100, paso: 1 },
)
/** `update:modelValue` sigue al ratón; `confirmar`, solo al soltar. */
const emit = defineEmits<{ confirmar: [valor: number] }>()
const modelo = defineModel<number>({ required: true })
const id = useId()

const lleno = computed(() => {
  const tramo = props.max - props.min
  return `${tramo > 0 ? Math.min(Math.max((modelo.value - props.min) / tramo, 0), 1) * 100 : 0}%`
})
const valor = (e: Event) => Number((e.target as HTMLInputElement).value)
</script>

<template>
  <div class="flex min-w-0 flex-col" :class="etiquetaOculta ? '' : 'gap-2'">
    <div :class="etiquetaOculta ? 'sr-only' : 'flex items-baseline justify-between gap-3'">
      <label :for="id" class="text-14 font-medio">{{ etiqueta }}</label>
      <span v-if="!etiquetaOculta" class="cifras text-14 text-texto-suave" aria-hidden="true">{{ textoValor }}</span>
    </div>
    <input
      :id="id"
      type="range"
      class="rango"
      v-bind="$attrs"
      :min="min"
      :max="max"
      :step="paso"
      :value="modelo"
      :style="{ '--lleno': lleno }"
      :disabled="desactivado"
      :aria-valuetext="textoValor"
      :aria-describedby="desactivado && motivo ? `${id}-motivo` : undefined"
      @input="modelo = valor($event)"
      @change="emit('confirmar', valor($event))"
    />
    <p v-if="desactivado && motivo" :id="`${id}-motivo`" class="text-12 text-texto-suave">{{ motivo }}</p>
  </div>
</template>
