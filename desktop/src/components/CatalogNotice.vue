<script setup lang="ts">
import { AvisoEstado, BotonBase } from '@fravelz/vue'
import { computed } from 'vue'
import { useCatalog } from '../stores/catalog'

/** Si Rust no contesta, no se sabe qué motores hay: se dice y se ofrece reintentar. */
const catalog = useCatalog()
const error = computed(() => catalog.statusError ?? catalog.voicesError)
const busy = computed(() => catalog.checking || catalog.loadingVoices)
</script>

<template>
  <AvisoEstado
    v-if="error"
    tipo="error"
    :titulo="catalog.statusError ? 'No se pudo comprobar qué motores hay' : 'No se pudo leer la lista de voces'"
    persistente
  >
    {{ error.message }}<template v-if="error.hint"> · {{ error.hint }}</template>
    <template v-if="catalog.statusError"><br />Al generar, la app lo vuelve a comprobar.</template>
    <template #acciones>
      <BotonBase tamano="compacto" :cargando="busy" texto-cargando="Comprobando…" @click="catalog.retry()">
        Reintentar
      </BotonBase>
    </template>
  </AvisoEstado>
</template>
