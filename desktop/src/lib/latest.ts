/** Ejecuta `task` de una en una. Lo que llega mientras tanto se resume en el
 *  último valor: los intermedios ya no interesan. `task` no debe rechazar. */
export function latest<T>(task: (value: T) => Promise<void>): (value: T) => void {
  let running = false
  let next: { value: T } | null = null
  return async (value) => {
    next = { value }
    if (running) return
    running = true
    while (next) {
      const { value: current }: { value: T } = next
      next = null
      await task(current)
    }
    running = false
  }
}
