<script setup lang="ts">
import { AvisoEstado, BotonBase, DialogoBase } from '@fravelz/vue'
import { ref } from 'vue'
import { PATH_NAMES } from '../lib/engines'
import { ipc } from '../lib/ipc'
import type { AppError, PathKey } from '../lib/types'
import { useCatalog } from '../stores/catalog'
import { useSettings } from '../stores/settings'
import Esqueleto from './ui/Esqueleto.vue'

/** De dónde salen los motores locales. El diálogo de carpetas lo abre Rust. */
const catalog = useCatalog()
const settings = useSettings()
const open = ref(false)
/** Qué botón trabaja, para que solo ese muestre la carga. */
const busy = ref<string | null>(null)
const error = ref<AppError | null>(null)

async function change(key: PathKey, action: 'chooseEnginePath' | 'resetEnginePath') {
  if (busy.value) return
  busy.value = `${action}:${key}`
  error.value = null
  try {
    const saved = await ipc[action](key)
    if (!saved) return
    settings.adopt(saved)
    await catalog.refresh()
  } catch (cause) {
    error.value = cause as AppError
  } finally {
    busy.value = null
  }
}
function close() {
  open.value = false
  error.value = null
}
</script>

<template>
  <div>
    <BotonBase tamano="compacto" @click="open = true">Rutas de los motores…</BotonBase>
    <DialogoBase
      :abierto="open"
      titulo="Rutas de los motores"
      descripcion="La app usa los entornos y modelos que ya están en este equipo. No instala ni descarga nada."
      texto-cerrar="Cerrar"
      @cerrar="close"
    >
      <AvisoEstado v-if="error" tipo="error" :titulo="error.message" class="mb-3" @cerrar="error = null" />
      <div v-if="!catalog.status && catalog.checking" class="flex flex-col gap-4" aria-busy="true">
        <p role="status" class="sr-only">Comprobando las rutas…</p>
        <div v-for="n in 3" :key="n" class="flex flex-col gap-2">
          <Esqueleto ancho="40%" />
          <Esqueleto alto="0.75rem" />
        </div>
      </div>
      <AvisoEstado
        v-else-if="!catalog.status"
        tipo="error"
        titulo="No se pudieron leer las rutas"
        accion="Reintentar"
        persistente
        @accion="catalog.refresh()"
      >
        {{ catalog.statusError?.message ?? 'La app no ha contestado.' }}
      </AvisoEstado>
      <ul v-else class="flex flex-col gap-4">
        <li v-for="p in catalog.status?.paths" :key="p.key" class="flex flex-col gap-1">
          <p class="text-14 font-medio">{{ PATH_NAMES[p.key] }}</p>
          <p class="cifras text-12 wrap-anywhere text-texto-suave">{{ p.path }}</p>
          <p v-if="p.error" class="text-12 text-aviso">No existe o no es lo que se espera</p>
          <div class="mt-1 flex flex-wrap gap-2">
            <BotonBase
              tamano="compacto"
              :desactivado="!!busy && busy !== `chooseEnginePath:${p.key}`"
              :cargando="busy === `chooseEnginePath:${p.key}`"
              texto-cargando="Eligiendo…"
              :aria-label="`Cambiar: ${PATH_NAMES[p.key]}`"
              @click="change(p.key, 'chooseEnginePath')"
            >
              Cambiar…
            </BotonBase>
            <BotonBase
              v-if="p.custom"
              tamano="compacto"
              :desactivado="!!busy && busy !== `resetEnginePath:${p.key}`"
              :cargando="busy === `resetEnginePath:${p.key}`"
              :aria-label="`Usar la de por defecto: ${PATH_NAMES[p.key]}`"
              @click="change(p.key, 'resetEnginePath')"
            >
              Usar la de por defecto
            </BotonBase>
          </div>
        </li>
      </ul>
    </DialogoBase>
  </div>
</template>
