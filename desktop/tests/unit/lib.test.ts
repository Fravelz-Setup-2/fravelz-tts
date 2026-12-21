import { describe, expect, it } from 'vitest'
import { clock, countWords, spokenTime } from '../../src/lib/format'
import { toAppError } from '../../src/lib/ipc'
import { latest } from '../../src/lib/latest'

describe('format', () => {
  it('muestra minutos y segundos, y horas si las hay', () => {
    expect(clock(0)).toBe('00:00')
    expect(clock(98_400)).toBe('01:38')
    expect(clock(3_725_000)).toBe('1:02:05')
  })
  it('dice el tiempo en palabras para el lector', () => {
    expect(spokenTime(1_000)).toBe('1 segundo')
    expect(spokenTime(60_000)).toBe('1 minuto')
    expect(spokenTime(98_000)).toBe('1 minuto y 38 segundos')
    expect(spokenTime(125_000)).toBe('2 minutos y 5 segundos')
  })
  it('cuenta palabras sin contar espacios sobrantes', () => {
    expect(countWords('')).toBe(0)
    expect(countWords('  hola   mundo\n\n otra ')).toBe(3)
  })
})

describe('toAppError', () => {
  it('respeta un error de Rust y envuelve lo demás', () => {
    const rust = { code: 'NETWORK', message: 'Sin red', hint: null }
    expect(toAppError(rust)).toBe(rust)
    expect(toAppError(new Error('boom'))).toEqual({ code: 'IO', message: 'boom', hint: null })
    expect(toAppError('texto')).toEqual({ code: 'IO', message: 'texto', hint: null })
  })
})

describe('latest', () => {
  it('ejecuta de una en una y salta los valores intermedios', async () => {
    const seen: number[] = []
    let release!: () => void
    const run = latest(async (n: number) => {
      seen.push(n)
      if (n === 1) await new Promise<void>((r) => (release = r))
    })
    run(1)
    run(2)
    run(3)
    run(4)
    expect(seen).toEqual([1])
    release()
    await new Promise((r) => setTimeout(r))
    expect(seen).toEqual([1, 4])
  })
})
