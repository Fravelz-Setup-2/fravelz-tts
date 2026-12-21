<script setup lang="ts">
import { AvisoEstado, BotonBase, DialogoBase } from '@fravelz/vue'
import { ref } from 'vue'
import { PATH_NAMES } from '../lib/engines'
import { ipc } from '../lib/ipc'
import type { AppError, PathKey } from '../lib/types'
import { useCatalog } from '../stores/catalog'
import { useSettings } from '../stores/settings'

/** De dónde salen los motores locales. El diálogo de carpetas lo abre Rust. */
const catalog = useCatalog()
const settings = useSettings()
const open = ref(false)
const busy = ref(false)
const error = ref<AppError | null>(null)

async function change(key: PathKey, action: 'chooseEnginePath' | 'resetEnginePath') {
  if (busy.value) return
  busy.value = true
  error.value = null
  try {
    const saved = await ipc[action](key)
    if (!saved) return
    settings.adopt(saved)
    await catalog.refresh()
  } catch (cause) {
    error.value = cause as AppError
  } finally {
    busy.value = false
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
      <ul class="flex flex-col gap-4">
        <li v-for="p in catalog.status?.paths" :key="p.key" class="flex flex-col gap-1">
          <p class="text-14 font-medio">{{ PATH_NAMES[p.key] }}</p>
          <p class="cifras text-12 wrap-anywhere text-texto-suave">{{ p.path }}</p>
          <p v-if="p.error" class="text-12 text-aviso">No existe o no es lo que se espera</p>
          <div class="mt-1 flex flex-wrap gap-2">
            <BotonBase
              tamano="compacto"
              :desactivado="busy"
              :aria-label="`Cambiar: ${PATH_NAMES[p.key]}`"
              @click="change(p.key, 'chooseEnginePath')"
            >
              Cambiar…
            </BotonBase>
            <BotonBase
              v-if="p.custom"
              tamano="compacto"
              :desactivado="busy"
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
