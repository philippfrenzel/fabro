/** How the costs page writes amounts, tokens and sizes, and its drop-downs. */
import { formatTokenCount, formatUsdMicros } from "../../lib/format";

export const EMPTY_VALUE = "—";

export function usd(micros: number | null | undefined): string {
  return formatUsdMicros(micros) ?? EMPTY_VALUE;
}

export function tokens(value: number): string {
  return formatTokenCount(value, { compactDecimal: true });
}

export function sizeLabel(size: string | null | undefined): string {
  return size ?? "no size";
}

export const SELECT_CLASS =
  "min-h-11 rounded-lg bg-card px-3 text-fg outline-1 -outline-offset-1 outline-line-strong focus:outline-2 focus:outline-teal-500";
