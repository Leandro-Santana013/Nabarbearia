import { describe, expect, it } from 'vitest'
import { apiErrorMessage } from './api-errors'

describe('apiErrorMessage', () => {
  it('distinguishes login 401 from expired session 401', () => {
    expect(apiErrorMessage('UNAUTHORIZED', 401, true)).toBe('E-mail ou senha incorretos.')
    expect(apiErrorMessage('UNAUTHORIZED', 401, false)).toBe(
      'Sua sessão expirou. Entre novamente para continuar.',
    )
  })

  it('returns the mapped message for known API error codes', () => {
    expect(apiErrorMessage('SLOT_UNAVAILABLE', 409)).toBe(
      'Este horário está indisponível ou bloqueado. Escolha outro horário.',
    )
    expect(apiErrorMessage('STAFF_ONLY', 403)).toBe(
      'Este acesso é exclusivo para barbeiros e proprietário.',
    )
  })

  it('falls back by HTTP status for unknown codes and ignores Object.prototype keys', () => {
    expect(apiErrorMessage('UNKNOWN_CODE', 403)).toBe(
      'Sua conta não tem permissão para realizar esta ação.',
    )
    expect(apiErrorMessage('UNKNOWN_CODE', 409)).toBe(
      'Os dados mudaram ou o horário ficou indisponível. Atualize a agenda e tente novamente.',
    )
    expect(apiErrorMessage('UNKNOWN_CODE', 429)).toBe(
      'Muitas tentativas em pouco tempo. Aguarde um minuto e tente novamente.',
    )
    expect(apiErrorMessage('toString', 500)).toBe(
      'Não foi possível concluir a operação. Tente novamente.',
    )
  })
})
