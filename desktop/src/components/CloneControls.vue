<script setup lang="ts">
import { AvisoEstado, BotonBase, EstadoVacio, SelectorBase } from '@fravelz/vue'
import { computed, ref } from 'vue'
import { CLONE_LANGUAGES } from '../lib/engines'
import { clock } from '../lib/format'
import type { AppError, CloneOptions } from '../lib/types'
import { useCatalog } from '../stores/catalog'
import { useMessages } from '../stores/messages'
import { CLONE_DEFAULTS, useSettings } from '../stores/settings'
import ControlRango from './ui/ControlRango.vue'
import Esqueleto from './ui/Esqueleto.vue'

/** Referencia y parámetros de Chatterbox. Los rangos son los de `CloneOptions` en Rust. */
const catalog = useCatalog()
const messages = useMessages()
const settings = useSettings()
const choosing = ref(false)

const field = <K extends keyof CloneOptions>(key: K) =>
  computed({
    get: () => settings.values.clone[key],
    set: (value: CloneOptions[K] | null) => value !== null && settings.updateClone({ [key]: value }),
  })
const reference = field('reference')
const language = field('language')

const references = computed(() =>
  (catalog.references ?? []).map((r) => ({
    valor: r.id,
    texto: `${r.name} · ${r.durationMs === null ? 'no se puede leer' : clock(r.durationMs)}`,
    desactivada: r.durationMs === null,
  })),
)
const languages = CLONE_LANGUAGES.map(([valor, texto]) => ({ valor, texto }))
const ranges = [
  { key: 'exaggeration', label: 'Expresividad (exaggeration)', min: 0.25, max: 1.5 },
  { key: 'cfgWeight', label: 'Ritmo (cfg_weight)', min: 0, max: 1 },
  { key: 'temperature', label: 'Variación (temperature)', min: 0.3, max: 1.5 },
] as const
const decimal = new Intl.NumberFormat('es', { minimumFractionDigits: 2 })

async function choose() {
  if (choosing.value) return
  choosing.value = true
  try {
    if (await settings.chooseReference()) await catalog.refresh()
  } catch (error) {
    messages.showError(error as AppError)
  } finally {
    choosing.value = false
  }
}
const reset = () => settings.update({ clone: { ...CLONE_DEFAULTS, reference: settings.values.clone.reference } })
</script>

<template>
  <div class="flex min-w-0 flex-col gap-4">
    <AvisoEstado tipo="aviso" titulo="Clona solo tu voz o una con permiso" persistente>
      La persona de la referencia tiene que haber dado su consentimiento.
    </AvisoEstado>
    <div class="flex flex-col gap-2" :aria-busy="catalog.references === null && catalog.checking">
      <template v-if="catalog.references === null && catalog.checking">
        <p class="text-14 font-medio">Voz de referencia</p>
        <Esqueleto alto="2.5rem" />
        <p role="status" class="sr-only">Buscando audios de referencia…</p>
      </template>
      <EstadoVacio
        v-else-if="catalog.references?.length === 0"
        titulo="No hay audios de referencia"
        texto="Chatterbox imita la voz de un audio. Elige un WAV de unos segundos o revisa su carpeta en «Rutas de los motores…»."
      />
      <SelectorBase v-else v-model="reference" etiqueta="Voz de referencia" :opciones="references" texto-vacio="Elige un audio" />
      <BotonBase tamano="compacto" class="self-start" :cargando="choosing" texto-cargando="Eligiendo…" @click="choose">
        Elegir otro archivo…
      </BotonBase>
    </div>
    <details>
      <summary class="cursor-pointer text-14 font-medio">Ajustes de la clonación</summary>
      <div class="mt-3 flex flex-col gap-4">
        <SelectorBase v-model="language" etiqueta="Idioma" :opciones="languages" />
        <ControlRango
          v-for="r in ranges"
          :key="r.key"
          :model-value="settings.values.clone[r.key]"
          :etiqueta="r.label"
          :min="r.min"
          :max="r.max"
          :paso="0.05"
          :texto-valor="decimal.format(settings.values.clone[r.key])"
          @update:model-value="settings.updateClone({ [r.key]: $event })"
        />
        <BotonBase tamano="compacto" class="self-start" @click="reset">Restablecer valores</BotonBase>
      </div>
    </details>
  </div>
</template>
