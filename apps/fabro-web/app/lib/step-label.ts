/**
 * A step's name as a person would write it: `run_tests` becomes "Run tests".
 * A label that already reads as words is kept as it is.
 */
export function stepLabel(name: string): string {
  const words = /\s/.test(name.trim()) ? name.trim() : name.replace(/[_-]+/g, " ").trim();
  return words.charAt(0).toUpperCase() + words.slice(1);
}
