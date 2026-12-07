/** Days since 1970-01-01 of the proleptic Gregorian date, or null when it is not a real date or its year is under 100 (where `Date.UTC` reads a year as 19xx). */
export function civilDays(year: number, month: number, day: number): number | null {
  const leap = year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0);
  const length = month === 2 ? (leap ? 29 : 28) : month === 4 || month === 6 || month === 9 || month === 11 ? 30 : 31;
  if (year < 100 || month < 1 || month > 12 || day < 1 || day > length) return null;
  const y = month < 3 ? year - 1 : year; // the year counts from March, so the leap day is its last
  const era = Math.floor(y / 400);
  const yearOfEra = y - era * 400;
  const dayOfYear = Math.floor((153 * (month > 2 ? month - 3 : month + 9) + 2) / 5) + day - 1;
  return era * 146097 + yearOfEra * 365 + Math.floor(yearOfEra / 4) - Math.floor(yearOfEra / 100) + dayOfYear - 719468;
}
