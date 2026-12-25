<script setup lang="ts">
/** Hueco de algo que aún no ha llegado. Sin pulso si se pide menos movimiento.
 *  Candidato para fravelz-ui. */
withDefaults(defineProps<{ alto?: string; ancho?: string }>(), { alto: '1rem', ancho: '100%' })
</script>

<template>
  <span
    aria-hidden="true"
    class="block animate-pulse rounded-control bg-superficie-elevada motion-reduce:animate-none"
    :style="{ height: alto, width: ancho }"
  />
</template>
