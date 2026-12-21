<script setup lang="ts">
import { computed, useId } from 'vue'
import { engineInfo, ENGINES } from '../lib/engines'
import type { EngineKind } from '../lib/types'
import { useCatalog } from '../stores/catalog'
import { useSettings } from '../stores/settings'
import { useSynthesis } from '../stores/synthesis'
import InstallNotice from './InstallNotice.vue'

const catalog = useCatalog()
const settings = useSettings()
const synthesis = useSynthesis()
const id = useId()
const engine = computed({
  get: () => settings.values.engine,
  set: (value: EngineKind) => settings.update({ engine: value }),
})
const options = computed(() =>
  ENGINES.map((info) => {
    const status = catalog.status?.[info.kind]
    return { ...info, missing: status && !status.available ? (status.error?.message ?? 'No está disponible') : null }
  }),
)
</script>

<template>
  <div class="flex min-w-0 flex-col gap-2">
    <!-- Uno que falta también se puede elegir: así se ve qué hacer para tenerlo. -->
    <fieldset class="min-w-0">
      <legend class="mb-2 text-14 font-medio">Motor</legend>
      <div class="flex flex-col gap-px rounded-control border border-borde-control bg-superficie-hundida">
        <label
          v-for="o in options"
          :key="o.kind"
          class="relative flex min-h-control-minimo cursor-pointer flex-wrap items-center justify-between gap-x-3 rounded-control border border-transparent px-3 py-1 text-14 text-texto-suave transition-colors hover:bg-superficie-elevada hover:text-texto active:bg-acento-pulsado has-checked:border-acento has-checked:bg-acento-suave has-checked:font-medio has-checked:text-acento-fuerte has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-acento"
        >
          <input
            v-model="engine"
            type="radio"
            :name="id"
            :value="o.kind"
            :aria-label="o.missing ? `${o.name} (no disponible)` : o.name"
            :aria-describedby="`${id}-${o.kind}`"
            class="sr-only"
          />
          <span>{{ o.name }}<template v-if="o.missing"> (no disponible)</template></span>
          <span :id="`${id}-${o.kind}`" class="text-12 font-normal">{{ o.missing && engine !== o.kind ? o.missing : o.tags }}</span>
        </label>
      </div>
    </fieldset>
    <p class="text-12 text-texto-suave">{{ engineInfo(engine).detail }}</p>
    <InstallNotice v-if="synthesis.problem" :error="synthesis.problem" />
  </div>
</template>
