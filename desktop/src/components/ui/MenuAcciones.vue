<script setup lang="ts" generic="T extends string">
import { BotonIcono } from '@fravelz/vue'
import { onBeforeUnmount, onMounted, ref, useId, useTemplateRef, type Component } from 'vue'
import { IconMore } from '../../icons'

/** Botón que despliega acciones secundarias. Candidato al kit, que no tiene menú. */
defineProps<{
  etiqueta: string
  acciones: readonly { id: T; texto: string; icono: Component; desactivada?: boolean }[]
}>()
const emit = defineEmits<{ elegir: [id: T] }>()

const id = useId()
const abierto = ref(false)
const raiz = useTemplateRef('raiz')
const boton = useTemplateRef('boton')

const fuera = (destino: EventTarget | null) => !(destino instanceof Node && raiz.value?.contains(destino))
function cerrar() {
  abierto.value = false
  boton.value?.enfocar()
}
function alEscape(e: KeyboardEvent) {
  if (!abierto.value) return
  // Solo cierra el menú: no llega al atajo que cancela la síntesis.
  e.preventDefault()
  cerrar()
}
function elegir(accion: T) {
  cerrar()
  emit('elegir', accion)
}
const alPulsarFuera = (e: PointerEvent) => {
  if (fuera(e.target)) abierto.value = false
}
/** Sin destino conocido no se cierra: en WebKit un clic puede no mover el foco. */
const alSalir = (e: FocusEvent) => {
  if (e.relatedTarget && fuera(e.relatedTarget)) abierto.value = false
}
onMounted(() => document.addEventListener('pointerdown', alPulsarFuera))
onBeforeUnmount(() => document.removeEventListener('pointerdown', alPulsarFuera))
</script>

<template>
  <div ref="raiz" class="relative" @keydown.escape="alEscape" @focusout="alSalir">
    <BotonIcono
      ref="boton"
      :etiqueta="etiqueta"
      :icono="IconMore"
      :aria-expanded="abierto"
      :aria-controls="abierto ? id : undefined"
      @click="abierto = !abierto"
    />
    <ul
      v-if="abierto"
      :id="id"
      class="absolute right-0 bottom-full z-10 mb-2 flex min-w-max flex-col gap-1 rounded-interno border border-borde-control bg-superficie-elevada p-1 shadow-menu"
    >
      <li v-for="a in acciones" :key="a.id">
        <button
          type="button"
          :disabled="a.desactivada"
          class="flex min-h-control-principal w-full items-center gap-2 rounded-control px-3 text-14 transition-colors not-disabled:hover:bg-acento-suave not-disabled:active:bg-acento-pulsado disabled:text-texto-tenue"
          @click="elegir(a.id)"
        >
          <component :is="a.icono" width="16" height="16" class="shrink-0" />{{ a.texto }}
        </button>
      </li>
    </ul>
  </div>
</template>
