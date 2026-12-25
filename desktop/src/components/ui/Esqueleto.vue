<script setup lang="ts">
/** Hueco de algo que aún no ha llegado. Sin pulso si se pide menos movimiento.
 *  Candidato para fravelz-ui. */
withDefaults(defineProps<{ alto?: string; ancho?: string }>(), { alto: '1rem', ancho: '100%' })
</script>

<template>
  <span
    aria-hidden="true"
    class="esqueleto-pulso block rounded-control bg-superficie-elevada"
    :style="{ height: alto, width: ancho }"
  />
</template>

<style scoped>
/* El tema de fravelz-ui borra --animate-*: animate-pulse no existe aquí. Se reutiliza el pulso local de caudal. */
.esqueleto-pulso {
  animation: esqueleto-pulso 1.8s ease-in-out infinite;
}
@keyframes esqueleto-pulso {
  50% {
    opacity: 0.55;
  }
}
@media (prefers-reduced-motion: reduce) {
  .esqueleto-pulso {
    animation: none;
  }
}
</style>
