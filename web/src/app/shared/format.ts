const numbers = new Intl.NumberFormat();
const dates = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short' });

/** `12,345` in the reader's locale. */
export function formatCount(value: number): string {
  return numbers.format(value);
}

/** A Unix time in seconds as a short local date and time. */
export function formatTime(unix: number): string {
  return dates.format(new Date(unix * 1000));
}

/** The base URL Last.fm clients use in place of `https://ws.audioscrobbler.com/2.0/`. */
export function apiBaseUrl(origin: string): string {
  return `${origin}/2.0/`;
}

const gigabytes = new Intl.NumberFormat(undefined, { maximumFractionDigits: 3 });

/** Decimal GB, with a lower bound for a new instance. */
export function formatStorage(bytes: number): string {
  if (bytes > 0 && bytes < 1_000_000) {
    return '<0.001 GB';
  }
  return gigabytes.format(bytes / 1_000_000_000) + ' GB';
}

const traffic = new Intl.NumberFormat(undefined, { maximumFractionDigits: 1 });

/** Decimal payload sizes, including small requests. */
export function formatBytes(bytes: number): string {
  if (bytes < 1000) {
    return numbers.format(bytes) + ' B';
  }
  if (bytes < 1_000_000) {
    return traffic.format(bytes / 1000) + ' kB';
  }
  if (bytes < 1_000_000_000) {
    return traffic.format(bytes / 1_000_000) + ' MB';
  }
  return traffic.format(bytes / 1_000_000_000) + ' GB';
}
