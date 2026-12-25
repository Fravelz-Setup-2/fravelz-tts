<script setup lang="ts">
import { SelectorBase } from '@fravelz/vue'
import { computed } from 'vue'
import { useCatalog } from '../stores/catalog'
import { useSettings } from '../stores/settings'
import Esqueleto from './ui/Esqueleto.vue'

const catalog = useCatalog()
const settings = useSettings()
const voice = computed({
  get: () => settings.voiceId,
  set: (id: string | null) => id && settings.chooseVoice(id),
})
// «Offline» sobra: el motor ya está elegido justo encima.
const options = computed(() =>
  catalog.voicesOf(settings.values.engine).map((v) => ({
    valor: v.id,
    texto: v.label.replace(/^Offline · /, '') + (catalog.installed(v) ? '' : v.kokoroVoice ? ' · no descargada' : ' · sin instalar'),
    // Las de Piper se instalan con un script; las de Kokoro, la app no puede traerlas.
    desactivada: !!v.kokoroVoice && !catalog.installed(v),
  })),
)
const help = computed(() =>
  options.value.some((o) => o.desactivada) ? 'La app no descarga las voces que faltan en la caché' : undefined,
)
</script>

<template>
  <!-- La primera vez, el hueco del selector mientras llegan las voces. -->
  <div v-if="catalog.loadingVoices && !catalog.voices.length" class="flex flex-col gap-2" aria-busy="true">
    <p class="text-14 font-medio">Voz</p>
    <Esqueleto alto="2.5rem" />
    <p role="status" class="sr-only">Cargando voces…</p>
  </div>
  <SelectorBase
    v-else
    v-model="voice"
    etiqueta="Voz"
    :opciones="options"
    :texto-vacio="catalog.voicesError ? 'No se pudieron leer las voces' : 'Este motor no tiene voces'"
    :desactivado="!options.length"
    :motivo="catalog.voicesError ? 'Pulsa «Reintentar» en el aviso de arriba' : undefined"
    :ayuda="help"
  />
</template>
