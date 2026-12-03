/**
 * Strip Windows verbatim path prefixes (`\\?\` / `\\?\UNC\`) for UI display
 * while preserving raw canonical paths for backend commands and database keys.
 */
export function formatDisplayPath(path: string | null | undefined): string {
  if (!path) return ''
  if (/^\\\\\?\\UNC\\/i.test(path)) {
    return `\\\\${path.slice(8)}`
  }
  if (path.startsWith('\\\\?\\')) {
    return path.slice(4)
  }
  return path
}
