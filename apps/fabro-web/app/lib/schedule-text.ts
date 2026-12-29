/** Says in words when an automation's schedule starts tasks. */

const WEEKDAYS = ["Sundays", "Mondays", "Tuesdays", "Wednesdays", "Thursdays", "Fridays", "Saturdays", "Sundays"];

/** A five-field expression the server might accept; only its shape is checked. */
export function isScheduleExpression(expression: string): boolean {
  const fields = expression.trim().split(/\s+/);
  return fields.length === 5 && fields.every((field) => /^[\da-z*/,-]+$/i.test(field));
}

/**
 * The schedule in words, such as "Mondays at 8:00 UTC". Schedules run in UTC.
 * One that has no short description comes back as it is written.
 */
export function scheduleText(expression: string): string {
  const written = expression.trim();
  const [minute = "", hour = "", day = "", month = "", weekday = ""] = written.split(/\s+/);
  if (!isScheduleExpression(written) || month !== "*") return written;

  const everyDay = day === "*" && weekday === "*";
  if (hour === "*" && everyDay) {
    if (minute === "*") return "Every minute";
    if (minute === "0") return "Every hour";
    const step = /^\*\/(\d+)$/.exec(minute)?.[1];
    if (step && 60 % Number(step) === 0) return `Every ${step} minutes`;
    return isWithin(minute, 59) ? `Every hour at ${Number(minute)} past` : written;
  }

  if (!isWithin(minute, 59) || !isWithin(hour, 23)) return written;
  const time = `at ${Number(hour)}:${minute.padStart(2, "0")} UTC`;
  if (everyDay) return `Every day ${time}`;
  if (day === "*") {
    if (weekday === "1-5") return `Weekdays ${time}`;
    const names = weekday.split(",").map((value) => (isWithin(value, 7) ? WEEKDAYS[Number(value)] : undefined));
    return names.includes(undefined) ? written : `${names.join(", ")} ${time}`;
  }
  if (weekday === "*" && isWithin(day, 31) && Number(day) > 0) return `Day ${Number(day)} of every month ${time}`;
  return written;
}

/** Whether `field` is one plain number up to `max`. */
function isWithin(field: string, max: number): boolean {
  return /^\d{1,2}$/.test(field) && Number(field) <= max;
}
