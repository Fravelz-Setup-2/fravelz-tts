import { defineStore } from 'pinia'
import { shallowRef } from 'vue'
import type { AppError } from '../lib/types'

export interface Message {
  kind: 'success' | 'info' | 'error'
  title: string
  detail?: string
  /** Ofrece repetir la síntesis con el motor local. */
  offerLocal?: boolean
  /** Ofrece repetir la síntesis tal cual. */
  retry?: boolean
}

/** El último aviso de la ventana. Uno nuevo sustituye al anterior. */
export const useMessages = defineStore('messages', () => {
  const current = shallowRef<Message | null>(null)
  const show = (message: Message) => void (current.value = message)
  const clear = () => void (current.value = null)
  const showError = (error: AppError, offerLocal = false, retry = false) =>
    show({ kind: 'error', title: error.message, detail: error.hint ?? undefined, offerLocal, retry })
  return { current, show, showError, clear }
})
