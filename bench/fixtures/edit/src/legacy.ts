export const LIMITS = {
  retries: 3,
  timeoutMs: 5000,
};

export function backoff(attempt: number): number {
  return Math.min(1000 * 2 ** attempt, 30000);
}

export function describe(attempt: number): string {
  return "attempt " + attempt;
}
