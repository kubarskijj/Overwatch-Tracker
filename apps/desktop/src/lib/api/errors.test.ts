import { describe, expect, it } from 'vitest';
import { isApiError, toApiError } from './errors';

describe('isApiError', () => {
  it('accepts an error the backend rejects with', () => {
    expect(isApiError({ kind: 'rate-limited', message: 'HTTP 429' })).toBe(true);
  });

  it('rejects anything else', () => {
    const notApiErrors = [
      null,
      'oops',
      new Error('x'),
      { kind: 'teapot', message: 'x' },
      { kind: 'network' },
    ];
    for (const value of notApiErrors) expect(isApiError(value)).toBe(false);
  });
});

describe('toApiError', () => {
  it('keeps an ApiError and turns anything else into internal', () => {
    const apiError = { kind: 'network', message: 'offline' } as const;
    expect(toApiError(apiError)).toBe(apiError);
    expect(toApiError(new Error('boom'))).toEqual({ kind: 'internal', message: 'boom' });
    expect(toApiError('boom')).toEqual({ kind: 'internal', message: 'boom' });
  });
});
