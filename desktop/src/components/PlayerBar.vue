<script setup lang="ts">
import { BotonBase } from '@fravelz/vue'
import { IconoCarpeta } from '@fravelz/vue/iconos'
import { computed } from 'vue'
import { IconSave } from '../icons'
import { usePlayer } from '../stores/player'
import BarraReproduccion from './ui/BarraReproduccion.vue'
import MenuAcciones from './ui/MenuAcciones.vue'

const player = usePlayer()
const empty = computed(() => !player.output)
const actions = computed(
  () =>
    [
      { id: 'save', texto: 'Guardar como…', icono: IconSave, desactivada: empty.value || player.saving, cargando: player.saving },
      { id: 'folder', texto: 'Abrir carpeta', icono: IconoCarpeta, desactivada: player.opening, cargando: player.opening },
    ] as const,
)
const run = (id: 'save' | 'folder') => (id === 'save' ? player.saveAs() : player.openFolder())
</script>

<template>
  <section
    aria-label="Reproductor"
    class="flex items-center gap-2 border-t border-borde bg-superficie px-4 py-3 medio:gap-4 medio:px-5"
  >
    <BarraReproduccion
      class="flex-1"
      :estado="player.state"
      :posicion-ms="player.positionMs"
      :duracion-ms="player.durationMs"
      :desactivada="empty"
      @alternar="player.toggle()"
      @parar="player.stop()"
      @saltar="player.seek($event)"
    >
      <span :title="player.output?.name">{{ player.output?.name ?? 'Genera un audio para escucharlo y guardarlo' }}</span>
    </BarraReproduccion>
    <div class="hidden shrink-0 items-center gap-2 medio:flex">
      <BotonBase
        v-for="a in actions"
        :key="a.id"
        :desactivado="a.desactivada && !a.cargando"
        :cargando="a.cargando"
        @click="run(a.id)"
      >
        <template #icono><component :is="a.icono" width="16" height="16" /></template>
        {{ a.texto }}
      </BotonBase>
    </div>
    <MenuAcciones class="medio:hidden" etiqueta="Más acciones" :acciones="actions" @elegir="run" />
  </section>
</template>
