import type { ApiError, ApiErrorKind } from './types';

const API_ERROR_KINDS: readonly ApiErrorKind[] = [
  'invalid-input',
  'network',
  'rate-limited',
  'source-unavailable',
  'source-format',
  'storage',
  'internal',
];

/** Narrows a caught value to the error a failed command rejects with. */
export function isApiError(value: unknown): value is ApiError {
  if (typeof value !== 'object' || value === null) return false;
  const { kind, message } = value as Record<string, unknown>;
  return API_ERROR_KINDS.includes(kind as ApiErrorKind) && typeof message === 'string';
}

/** Any caught value as an ApiError; unknown values become `internal`. */
export function toApiError(value: unknown): ApiError {
  if (isApiError(value)) return value;
  return { kind: 'internal', message: value instanceof Error ? value.message : String(value) };
}
