// IC timestamps arrive as exact decimal millisecond strings.
export function formatTimestamp(value: string): string {
  const instant = new Date(Number(value));
  return Number.isNaN(instant.getTime())
    ? `${value} ms since Unix epoch`
    : instant.toISOString();
}
