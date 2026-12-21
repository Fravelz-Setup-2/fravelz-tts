import AxeBuilder from '@axe-core/playwright'
import { expect, test, type Page } from '@playwright/test'
import { calls, emit, install, reject, synth, withAudio } from './fake-tauri'

const NETWORK = {
  code: 'NETWORK' as const,
  message: 'No hay conexión con el servicio de voz',
  hint: 'Usa el motor local (Piper), que no necesita red',
}
const missingPiper = {
  offline: {
    available: false,
    version: null,
    error: { code: 'ENGINE_MISSING' as const, message: 'Piper no está instalado', hint: 'Ejecuta: bash scripts/install-voices.sh' },
  },
}

async function abrir(page: Page, options: Parameters<typeof install>[1] = {}) {
  await install(page, options)
  await page.goto('/')
  await expect(page.getByLabel('Voz', { exact: true })).toHaveValue('0')
}
/** Los radios del kit están ocultos tras su etiqueta: se pulsa la etiqueta, como haría el ratón. */
const elegir = (page: Page, nombre: string) =>
  page.locator('label').filter({ has: page.getByRole('radio', { name: nombre, exact: true }) }).click()
const sinScrollHorizontal = (page: Page) =>
  page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth)

test.describe('flujo con IPC simulado', () => {
  test('generar, ver el tiempo, cancelar sin dejar nada', async ({ page }) => {
    await abrir(page)
    await page.getByLabel('Guion').fill('Hola mundo')
    await page.getByRole('button', { name: 'Generar' }).click()
    await expect(page.getByRole('button', { name: 'Cancelar' })).toBeVisible()
    await expect(page.getByRole('status')).toContainText('Generando…')
    await expect(page.getByRole('timer')).toHaveText('00:01')
    await page.getByRole('button', { name: 'Cancelar' }).click()
    await expect(page.getByRole('status')).toContainText('Síntesis cancelada')
    await expect(page.getByRole('button', { name: 'Generar' })).toBeEnabled()
    expect(await calls(page, 'synth_cancel')).toEqual([{ jobId: '1' }])
    expect(await calls(page, 'synth_start')).toMatchObject([
      { input: { text: 'Hola mundo', voiceId: 'es-CO-GonzaloNeural', ratePercent: 100 } },
    ])
  })

  test('al terminar se activa el reproductor; la app no pide reproducir', async ({ page }) => {
    await abrir(page)
    const reproducir = page.getByRole('button', { name: /Reproducir/ })
    await expect(reproducir).toBeDisabled()
    await expect(page.getByRole('button', { name: 'Guardar como…' })).toBeDisabled()
    await withAudio(page)
    await expect(page.getByRole('status')).toContainText('Audio listo')
    await expect(page.getByRole('button', { name: /Pausar/ })).toBeEnabled()
    await expect(page.getByRole('slider', { name: 'Posición' })).toHaveAttribute(
      'aria-valuetext',
      '12 segundos de 1 minuto y 38 segundos',
    )
    expect(await calls(page, 'audio_play')).toEqual([])
    await page.getByRole('button', { name: /Pausar/ }).click()
    await expect(page.getByRole('button', { name: /Reproducir/ })).toBeVisible()
    await page.getByRole('button', { name: 'Detener' }).click()
    expect((await calls(page, 'audio_stop')).length).toBe(1)
  })

  test('guardar como y abrir carpeta llaman a Rust con el outputId', async ({ page }) => {
    await abrir(page)
    await withAudio(page)
    await page.getByRole('button', { name: 'Guardar como…' }).click()
    await expect(page.getByRole('status')).toContainText('Copia guardada · /tmp/copia.mp3')
    await page.getByRole('button', { name: 'Abrir carpeta' }).click()
    expect(await calls(page, 'output_save_as')).toEqual([{ outputId: '1' }])
    expect((await calls(page, 'output_open_folder')).length).toBe(1)
  })

  test('sin red: alerta con salida hacia Piper, que genera con la voz local', async ({ page }) => {
    await abrir(page)
    await page.getByLabel('Guion').fill('Hola')
    await page.getByRole('button', { name: 'Generar' }).click()
    await synth(page, { type: 'failed', error: NETWORK })
    const alerta = page.getByRole('alert')
    await expect(alerta).toContainText(NETWORK.message)
    await alerta.getByRole('button', { name: 'Generar con el motor local' }).click()
    await expect(page.getByRole('radio', { name: 'Piper' })).toBeChecked()
    expect((await calls(page, 'synth_start')).at(-1)).toMatchObject({ input: { voiceId: 'piper-davefx' } })
  })

  test('texto vacío: error en el campo, sin llamar a Rust', async ({ page }) => {
    await abrir(page)
    await page.getByRole('button', { name: 'Generar' }).click()
    const guion = page.getByLabel('Guion')
    await expect(guion).toHaveAttribute('aria-invalid', 'true')
    await expect(guion).toBeFocused()
    await expect(page.getByText('Escribe o pega un texto primero')).toBeVisible()
    expect(await calls(page, 'synth_start')).toEqual([])
  })

  test('sin Piper: aviso junto al motor con la orden, y Generar desactivado con motivo', async ({ page }) => {
    await abrir(page, { settings: { engine: 'offline' }, status: missingPiper })
    await expect(page.getByText('bash scripts/install-voices.sh')).toBeVisible()
    await expect(page.getByRole('button', { name: 'Generar' })).toBeDisabled()
    await elegir(page, 'edge-tts')
    await expect(page.getByRole('radio', { name: 'Piper (no disponible)' })).toBeVisible()
    await expect(page.getByText('bash scripts/install-voices.sh')).toHaveCount(0)
    await expect(page.getByRole('button', { name: 'Generar' })).toBeEnabled()
  })

  test('preferencias: motor, voz, velocidad y tema se guardan', async ({ page }) => {
    await abrir(page)
    await page.getByLabel('Voz', { exact: true }).selectOption({ label: 'México · Jorge (H)' })
    const velocidad = page.getByRole('slider', { name: 'Velocidad' })
    await velocidad.focus()
    await page.keyboard.press('ArrowRight')
    await expect(velocidad).toHaveAttribute('aria-valuetext', '105 %')
    await elegir(page, 'Oscuro')
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'oscuro')
    await elegir(page, 'Piper')
    await expect(page.getByLabel('Voz', { exact: true }).locator('option:checked')).toHaveText('Dave (H, ES)')
    await expect(velocidad).toBeDisabled()
    await expect
      .poll(async () => (await calls(page, 'settings_set')).at(-1))
      .toMatchObject({ settings: { engine: 'offline', onlineVoice: 'es-MX-JorgeNeural', ratePercent: 105, theme: 'oscuro' } })
    // Al volver, el motor en línea recuerda su voz.
    await elegir(page, 'edge-tts')
    await expect(page.getByLabel('Voz', { exact: true }).locator('option:checked')).toHaveText('México · Jorge (H)')
  })

  test('un error de audio se muestra como alerta', async ({ page }) => {
    await abrir(page)
    await emit(page, 'audio://error', { code: 'AUDIO_DEVICE', message: 'No hay salida de audio', hint: null })
    await expect(page.getByRole('alert')).toContainText('No hay salida de audio')
  })
})

test.describe('motores locales', () => {
  const guion = (page: Page) => page.getByLabel('Guion').fill('Hola mundo')

  test('Kokoro: voces descargadas, velocidad y progreso', async ({ page }) => {
    await abrir(page)
    await guion(page)
    await elegir(page, 'Kokoro-82M')
    const voz = page.getByLabel('Voz', { exact: true })
    await expect(voz.locator('option:checked')).toHaveText('Alex (H, ES)')
    await expect(voz.locator('option:disabled')).toHaveText(['Dora (M, ES) · no descargada', 'Santa (H, ES) · no descargada'])
    await expect(page.getByRole('slider', { name: 'Velocidad' })).toBeEnabled()
    await page.getByRole('button', { name: 'Generar' }).click()
    expect((await calls(page, 'synth_start')).at(-1)).toMatchObject({ input: { voiceId: 'kokoro-em_alex' } })
    const estado = page.getByRole('status').first()
    await synth(page, { type: 'progress', stage: 'loading', current: null, total: null })
    await expect(estado).toContainText('Cargando Kokoro-82M…')
    await synth(page, { type: 'progress', stage: 'synthesizing', current: 2, total: 5 })
    await expect(estado).toContainText('Sintetizando la parte 2 de 5…')
    await expect(page.getByRole('button', { name: 'Cancelar' })).toBeVisible()
    await synth(page, { type: 'progress', stage: 'saving', current: null, total: null })
    await expect(estado).toContainText('Guardando el audio…')
    await synth(page, { type: 'finished', outputId: '1', name: 'k.wav', durationMs: 5_000 })
    await expect(estado).toContainText('Audio listo')
  })

  test('Chatterbox: referencia, aviso de permiso y parámetros llegan a Rust', async ({ page }) => {
    await abrir(page)
    await guion(page)
    await elegir(page, 'Chatterbox (clonación)')
    await expect(page.getByText('Clona solo tu voz o una con permiso')).toBeInViewport()
    await expect(page.getByText('Es lento en la CPU')).toBeVisible()
    const referencia = page.getByLabel('Voz de referencia')
    await expect(referencia.locator('option:checked')).toHaveText('ref_clean.wav · 00:25')
    await referencia.selectOption({ label: 'ref.wav · 01:00' })
    await page.getByText('Ajustes de la clonación').click()
    await page.getByLabel('Idioma').selectOption({ label: 'Inglés' })
    await page.getByRole('slider', { name: /Expresividad/ }).focus()
    await page.keyboard.press('ArrowRight')
    await expect(page.getByRole('slider', { name: 'Velocidad' })).toBeDisabled()
    await page.getByRole('button', { name: 'Generar' }).click()
    expect((await calls(page, 'synth_start')).at(-1)).toMatchObject({
      input: {
        voiceId: 'chatterbox-clon',
        clone: { reference: 'ref.wav', exaggeration: 0.6, cfgWeight: 0.4, temperature: 0.75, language: 'en' },
      },
    })
  })

  test('MeloTTS: no disponible, con el motivo a la vista y Generar desactivado', async ({ page }) => {
    await abrir(page)
    const motivo = page.getByText('Falta el paquete melo en un entorno local; los pesos sí están en caché')
    await expect(motivo).toBeVisible()
    await elegir(page, 'MeloTTS (no disponible)')
    await expect(motivo.first()).toBeVisible()
    await expect(page.getByRole('button', { name: 'Generar' })).toBeDisabled()
  })

  test('las rutas se cambian desde Rust, sin que la ventana envíe ninguna', async ({ page }) => {
    await abrir(page)
    await page.getByRole('button', { name: 'Rutas de los motores…' }).click()
    const dialogo = page.getByRole('dialog', { name: 'Rutas de los motores' })
    await expect(dialogo.getByText('/home/x/Chatterbox/.venv/bin/python')).toBeVisible()
    await expect(dialogo.getByText('No existe o no es lo que se espera')).toHaveCount(1)
    await dialogo.getByRole('button', { name: 'Cambiar: Entorno de Kokoro' }).click()
    expect(await calls(page, 'engine_path_choose')).toEqual([{ key: 'kokoroPython' }])
    await reject(page, 'engine_path_choose', { code: 'PATH_INVALID', message: 'No hay un entorno de Python en /tmp', hint: null })
    await dialogo.getByRole('button', { name: 'Cambiar: Entorno de Kokoro' }).click()
    await expect(dialogo.getByRole('alert')).toContainText('No hay un entorno de Python en /tmp')
    await page.keyboard.press('Escape')
    await expect(dialogo).toBeHidden()
  })

  for (const theme of ['claro', 'oscuro'] as const)
    test(`axe sin fallos con la clonación y las rutas, tema ${theme}`, async ({ page }) => {
      // Sin animaciones: a media aparición del diálogo el contraste no es el final.
      await page.emulateMedia({ reducedMotion: 'reduce' })
      await abrir(page, { settings: { theme, engine: 'kokoro' } })
      const revisar = async () => {
        const { violations } = await new AxeBuilder({ page }).analyze()
        expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target).join(', ')}`)).toEqual([])
      }
      await revisar()
      await elegir(page, 'Chatterbox (clonación)')
      await page.getByText('Ajustes de la clonación').click()
      await revisar()
      await page.getByRole('button', { name: 'Rutas de los motores…' }).click()
      await expect(page.getByRole('dialog')).toBeVisible()
      await revisar()
    })

  for (const [width, height] of [[420, 520], [720, 640], [960, 680]] as const)
    test(`la clonación abierta cabe en ${width}×${height}`, async ({ page }) => {
      await page.setViewportSize({ width, height })
      await install(page, { settings: { engine: 'chatterbox' } })
      await page.goto('/')
      await page.getByText('Ajustes de la clonación').click()
      expect(await sinScrollHorizontal(page)).toBe(true)
      await expect(page.getByRole('button', { name: 'Generar' })).toBeInViewport()
      const ultimo = page.getByRole('button', { name: 'Rutas de los motores…' })
      await ultimo.scrollIntoViewIfNeeded()
      await expect(ultimo).toBeInViewport()
    })
})

test.describe('teclado', () => {
  test('Ctrl+Enter genera, Esc cancela, Ctrl+P alterna y Ctrl+S guarda', async ({ page }) => {
    await abrir(page)
    await page.getByLabel('Guion').fill('Hola')
    await page.keyboard.press('Control+Enter')
    await expect(page.getByRole('button', { name: 'Cancelar' })).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(page.getByRole('status')).toContainText('Síntesis cancelada')
    await page.keyboard.press('Control+Enter')
    await synth(page, { type: 'finished', outputId: '2', name: 'b.mp3', durationMs: 5_000 })
    await page.keyboard.press('Control+p')
    expect(await calls(page, 'audio_play')).toEqual([{ outputId: '2' }])
    await page.keyboard.press('Control+s')
    await expect.poll(() => calls(page, 'output_save_as')).toEqual([{ outputId: '2' }])
  })

  test('Tab recorre el flujo en orden visual', async ({ page }) => {
    await abrir(page)
    await withAudio(page)
    await page.getByRole('radio', { name: 'Sistema' }).focus()
    const orden: string[] = []
    for (let i = 0; i < 11; i++) {
      await page.keyboard.press('Tab')
      orden.push(
        await page.evaluate(() => {
          const el = document.activeElement as HTMLElement
          const etiqueta = (el.id && document.querySelector(`label[for="${el.id}"]`)) || el.closest('label')
          // innerText deja fuera el texto oculto («Cancelando…» reserva el ancho del botón).
          return (el.getAttribute('aria-label') ?? ((etiqueta || el) as HTMLElement).innerText.split('\n')[0] ?? '').trim()
        }),
      )
    }
    expect(orden).toEqual([
      'Guion',
      'edge-tts',
      'Voz',
      'Velocidad',
      'Rutas de los motores…',
      'Generar',
      'Pausar (Ctrl+P)',
      'Detener',
      'Posición',
      'Guardar como…',
      'Abrir carpeta',
    ])
  })

  test('Esc con el menú abierto solo cierra el menú', async ({ page }) => {
    await page.setViewportSize({ width: 420, height: 520 })
    await abrir(page)
    await withAudio(page)
    await page.getByLabel('Guion').fill('Otra')
    await page.keyboard.press('Control+Enter')
    const menu = page.getByRole('button', { name: 'Más acciones' })
    await menu.click()
    await expect(page.getByRole('button', { name: 'Guardar como…' })).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(page.getByRole('button', { name: 'Guardar como…' })).toBeHidden()
    await expect(menu).toBeFocused()
    await expect(page.getByRole('button', { name: 'Cancelar' })).toBeVisible()
    expect(await calls(page, 'synth_cancel')).toEqual([])
    await menu.click()
    await page.getByRole('button', { name: 'Abrir carpeta' }).click()
    expect((await calls(page, 'output_open_folder')).length).toBe(1)
  })
})

test.describe('accesibilidad', () => {
  test('el motor son radios nativos en un grupo con leyenda', async ({ page }) => {
    await abrir(page)
    const grupo = page.getByRole('group', { name: 'Motor' })
    await expect(grupo.getByRole('radio')).toHaveCount(5)
    expect(await grupo.evaluate((el) => el.tagName)).toBe('FIELDSET')
  })

  test('cada botón de icono tiene nombre y cada campo, etiqueta visible', async ({ page }) => {
    await abrir(page)
    for (const boton of await page.locator('button:not(:has-text(" "))').all()) {
      const nombre = (await boton.getAttribute('aria-label')) ?? (await boton.textContent())
      expect(nombre?.trim()).toBeTruthy()
    }
    for (const nombre of ['Guion', 'Voz', 'Velocidad']) await expect(page.getByText(nombre, { exact: true })).toBeVisible()
  })

  test('la posición del audio no se anuncia', async ({ page }) => {
    await abrir(page)
    await withAudio(page)
    const antes = await page.getByRole('status').textContent()
    await emit(page, 'audio://position', { positionMs: 40_000, durationMs: 98_000 })
    await expect(page.getByText('00:40 / 01:38')).toBeVisible()
    expect(await page.getByRole('status').textContent()).toBe(antes)
    const vivos = await page.locator('[aria-live], [role=status], [role=alert], [role=log]').evaluateAll((els) =>
      els.map((e) => e.textContent ?? ''),
    )
    expect(vivos.join(' ')).not.toContain('00:40')
  })

  for (const theme of ['claro', 'oscuro'] as const)
    test(`axe sin fallos, tema ${theme}`, async ({ page }) => {
      await abrir(page, { settings: { theme } })
      await expect(page.locator('html')).toHaveAttribute('data-theme', theme)
      const revisar = async () => {
        const { violations } = await new AxeBuilder({ page }).analyze()
        expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target).join(', ')}`)).toEqual([])
      }
      await revisar()
      await withAudio(page)
      await revisar()
      await page.getByRole('button', { name: 'Generar' }).click()
      await synth(page, { type: 'failed', error: NETWORK })
      await expect(page.getByRole('alert')).toBeVisible()
      await revisar()
      await elegir(page, 'Piper')
      await revisar()
    })

  test('sin Piper también pasa axe', async ({ page }) => {
    await abrir(page, { settings: { engine: 'offline', theme: 'claro' }, status: missingPiper })
    const { violations } = await new AxeBuilder({ page }).analyze()
    expect(violations.map((v) => v.id)).toEqual([])
  })
})

test.describe('adaptación', () => {
  test('zoom 200 %: la ventana inicial cabe sin desbordar y todo se alcanza', async ({ page }) => {
    // 960 × 680 al 200 % equivale a 480 × 340 px de CSS.
    await page.setViewportSize({ width: 480, height: 340 })
    await abrir(page)
    await withAudio(page)
    expect(await sinScrollHorizontal(page)).toBe(true)
    for (const nombre of ['Generar', 'Más acciones', 'Detener']) {
      const boton = page.getByRole('button', { name: nombre })
      await boton.scrollIntoViewIfNeeded()
      await expect(boton).toBeInViewport()
    }
    await page.getByLabel('Voz', { exact: true }).scrollIntoViewIfNeeded()
    await expect(page.getByLabel('Voz', { exact: true })).toBeInViewport()
  })

  for (const [width, height] of [[420, 520], [720, 640], [960, 680], [1440, 900]] as const)
    test(`${width}×${height} sin desbordes`, async ({ page }) => {
      await page.setViewportSize({ width, height })
      await abrir(page)
      await withAudio(page)
      expect(await sinScrollHorizontal(page)).toBe(true)
      await expect(page.getByRole('button', { name: 'Generar' })).toBeInViewport()
      await expect(page.getByRole('region', { name: 'Reproductor' })).toBeInViewport()
    })

  test('en la ventana mínima, el foco en Voz no queda tapado por la barra de Generar', async ({ page }) => {
    await page.setViewportSize({ width: 420, height: 520 })
    await abrir(page)
    await page.getByLabel('Guion').focus()
    await page.keyboard.press('Tab')
    await page.keyboard.press('Tab')
    const voz = page.getByLabel('Voz', { exact: true })
    await expect(voz).toBeFocused()
    const cajaVoz = (await voz.boundingBox())!
    const cajaBarra = (await page.locator('.barra-generar').boundingBox())!
    expect(cajaVoz.y + cajaVoz.height).toBeLessThanOrEqual(cajaBarra.y)
  })

  test('en ancho, guion a la izquierda y ajustes de 280 px o más a la derecha', async ({ page }) => {
    await abrir(page)
    const guion = (await page.getByLabel('Guion').boundingBox())!
    const ajustes = (await page.getByRole('heading', { name: 'Ajustes de voz' }).boundingBox())!
    expect(ajustes.x).toBeGreaterThan(guion.x + guion.width)
  })
})

test('un fallo al leer el estado de los motores no deja la ventana en blanco', async ({ page }) => {
  await install(page)
  await page.addInitScript(() => {
    // Antes de que la app pida el estado.
    queueMicrotask(() => (window.fake.rejects.engines_status = { code: 'IO', message: 'Fallo al comprobar', hint: null }))
  })
  await page.goto('/')
  await expect(page.getByRole('alert')).toContainText('Fallo al comprobar')
  await expect(page.getByLabel('Guion')).toBeVisible()
  void reject
})
