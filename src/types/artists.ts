export type ArtistRole = 'artist' | 'source'
export type ArtistRule = { pattern: string; role: ArtistRole }
export type ArtistConfig = { enabled: boolean; rules: ArtistRule[] }
export type ArtistAccount = { id: number; handle: string; nickname: string | null }
export type ArtistDetail = {
  artist: ArtistAccount | null
  source: ArtistAccount | null
  mode: 'auto' | 'manual' | 'unknown'
}

export function artistName(account: ArtistAccount) {
  return account.nickname || '@' + account.handle
}
