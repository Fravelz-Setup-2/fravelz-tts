<script setup lang="ts">
import { computed } from 'vue'
import { engineInfo } from '../lib/engines'
import { useSettings } from '../stores/settings'
import ControlRango from './ui/ControlRango.vue'

const settings = useSettings()
const fixed = computed(() => engineInfo(settings.values.engine).fixedRate)
const rate = computed({
  get: () => settings.values.ratePercent,
  set: (ratePercent) => settings.update({ ratePercent }),
})
</script>

<template>
  <!-- Si no se puede cambiar, se muestra la velocidad que de verdad se usará. -->
  <ControlRango
    :model-value="fixed ? 100 : rate"
    etiqueta="Velocidad"
    :min="50"
    :max="200"
    :paso="5"
    :texto-valor="`${fixed ? 100 : rate} %`"
    :desactivado="!!fixed"
    :motivo="fixed"
    @update:model-value="rate = $event"
  />
</template>
