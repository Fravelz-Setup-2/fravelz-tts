import { useTema } from '@fravelz/vue'
import { watch } from 'vue'
import { useSettings } from '../stores/settings'

/** Une el tema del kit con las preferencias. Manda lo guardado por Rust; el kit
 *  deja una copia en `localStorage` para pintar sin destello al abrir. */
export function useTheme() {
  const settings = useSettings()
  const theme = useTema()
  theme.value = settings.values.theme
  watch(theme, (value) => settings.update({ theme: value }))
}
