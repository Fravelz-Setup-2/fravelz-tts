<script setup lang="ts">
import { SelectorBase } from '@fravelz/vue'
import { computed } from 'vue'
import { useCatalog } from '../stores/catalog'
import { useSettings } from '../stores/settings'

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
  <SelectorBase v-model="voice" etiqueta="Voz" :opciones="options" texto-vacio="Cargando voces…" :ayuda="help" />
</template>
