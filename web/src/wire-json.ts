export function wireJson(value: unknown): string {
  if (typeof value === 'number') {
    if (!Number.isFinite(value)) throw new TypeError('Wire JSON numeric values must be finite');
    if (Object.is(value, -0)) return '-0.0';
  }
  if (Array.isArray(value)) return '[' + Array.from(value, item => wireJson(item ?? null)).join(',') + ']';
  if (value && typeof value === 'object') {
    return '{' + Object.entries(value)
      .filter(([, field]) => field !== undefined)
      .map(([key, field]) => JSON.stringify(key) + ':' + wireJson(field))
      .join(',') + '}';
  }
  const encoded = JSON.stringify(value);
  if (encoded === undefined) throw new TypeError('Unsupported wire JSON value');
  return encoded;
}
