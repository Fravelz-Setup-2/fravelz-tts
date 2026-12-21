import { readFileSync } from 'node:fs'
import { expect, test } from '@playwright/test'
import { install, withAudio } from './fake-tauri'

// Solo con CAPTURAS=1: rehace desktop/capturas/.
test.skip(!process.env.CAPTURAS, 'CAPTURAS=1 para rehacerlas')
const script = readFileSync(new URL('../../f0/guion-tres-parrafos.txt', import.meta.url), 'utf8')
const missing = {
  code: 'ENGINE_MISSING' as const,
  message: 'Piper no está instalado',
  hint: 'Ejecuta: bash scripts/install-voices.sh',
}

for (const theme of ['claro', 'oscuro'] as const)
  for (const [width, height] of [[420, 520], [720, 640], [960, 680], [1440, 900]] as const)
    test(`${theme} ${width}`, async ({ page }) => {
      await page.setViewportSize({ width, height })
      await install(page, { settings: { theme } })
      await page.goto('/')
      await expect(page.getByLabel('Voz', { exact: true })).toHaveValue('0')
      const shot = (name: string) => page.screenshot({ path: `capturas/${name}-${theme}-${width}.png`, animations: 'disabled' })
      await shot('inicio')
      await withAudio(page)
      await page.getByLabel('Guion').fill(script)
      await shot('audio')
    })

for (const theme of ['claro', 'oscuro'] as const)
  test(`estados ${theme}`, async ({ page }) => {
    await install(page, {
      settings: { theme, engine: 'offline' },
      status: { offline: { available: false, version: null, error: missing } },
    })
    await page.goto('/')
    await expect(page.getByText('Piper no está instalado').first()).toBeVisible()
    await page.screenshot({ path: `capturas/sin-piper-${theme}-960.png` })
  })

for (const theme of ['claro', 'oscuro'] as const)
  for (const width of [420, 960])
    test(`motores locales ${theme} ${width}`, async ({ page }) => {
      await page.setViewportSize({ width, height: 680 })
      await install(page, { settings: { theme, engine: 'kokoro' } })
      await page.goto('/')
      await expect(page.getByLabel('Voz', { exact: true })).toHaveValue('0')
      const shot = (name: string) => page.screenshot({ path: `capturas/${name}-${theme}-${width}.png`, animations: 'disabled' })
      await shot('kokoro')
      await page.locator('label').filter({ hasText: 'Chatterbox' }).click()
      await page.getByLabel('Guion').fill(script)
      await shot('chatterbox')
      await page.getByRole('button', { name: 'Rutas de los motores…' }).click()
      await shot('rutas')
    })

for (const theme of ['claro', 'oscuro'] as const)
  test(`error y trabajo ${theme}`, async ({ page }) => {
    await install(page, { settings: { theme } })
    await page.goto('/')
    await page.getByLabel('Guion').fill(script)
    await page.getByRole('button', { name: 'Generar' }).click()
    await expect(page.getByRole('timer')).toHaveText('00:01')
    await page.screenshot({ path: `capturas/generando-${theme}-960.png`, animations: 'disabled' })
    await page.evaluate(() =>
      window.fake.synth({
        type: 'failed',
        error: { code: 'NETWORK', message: 'No hay conexión con el servicio de voz', hint: 'Usa el motor local (Piper), que no necesita red' },
      }),
    )
    await expect(page.getByRole('alert')).toBeVisible()
    await page.screenshot({ path: `capturas/sin-red-${theme}-960.png` })
  })
