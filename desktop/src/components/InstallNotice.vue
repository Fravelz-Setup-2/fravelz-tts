<script setup lang="ts">
import { AvisoEstado, BotonBase } from '@fravelz/vue'
import { computed } from 'vue'
import type { AppError } from '../lib/types'
import { useCatalog } from '../stores/catalog'

/** Qué falta, junto a su control, con la orden para instalarlo. */
const props = defineProps<{ error: AppError }>()
const catalog = useCatalog()
const command = computed(() => /^Ejecuta: (.+)$/.exec(props.error.hint ?? '')?.[1])
</script>

<template>
  <AvisoEstado tipo="aviso" :titulo="error.message" persistente>
    <template v-if="command">
      Instálalo con esta orden:
      <code class="cifras mt-1 block rounded-control bg-superficie-hundida px-2 py-1 text-12 text-texto select-all">{{ command }}</code>
    </template>
    <template v-else-if="error.hint">{{ error.hint }}</template>
    <template #acciones>
      <BotonBase tamano="compacto" :cargando="catalog.checking" texto-cargando="Comprobando…" @click="catalog.refresh()">
        Comprobar de nuevo
      </BotonBase>
    </template>
  </AvisoEstado>
</template>
