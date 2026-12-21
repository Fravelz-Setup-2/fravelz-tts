const pad = (n: number) => String(n).padStart(2, '0')

/** «01:38» o «1:02:05». */
export function clock(ms: number): string {
  const total = Math.floor(ms / 1000)
  const [h, m, s] = [Math.floor(total / 3600), Math.floor(total / 60) % 60, total % 60]
  return h ? `${h}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`
}

/** Para lectores de pantalla: «1 minuto y 38 segundos». */
export function spokenTime(ms: number): string {
  const total = Math.floor(ms / 1000)
  const unit = (n: number, name: string) => `${n} ${name}${n === 1 ? '' : 's'}`
  const [m, s] = [Math.floor(total / 60), total % 60]
  if (!m) return unit(s, 'segundo')
  return s ? `${unit(m, 'minuto')} y ${unit(s, 'segundo')}` : unit(m, 'minuto')
}

export const countWords = (text: string) => text.trim().split(/\s+/u).filter(Boolean).length
