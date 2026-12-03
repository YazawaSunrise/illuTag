export type ArtistRole = 'source' | 'artist'

export type ArtistRule = {
  pattern: string
  role: ArtistRole
}

export type ArtistConfig = {
  enabled: boolean
  rules: ArtistRule[]
  repostHandles: string[]
}

export type ArtistAccount = {
  id: number
  handle: string
  nickname: string | null
}

export type ArtistDetail = {
  artist: ArtistAccount | null
  source: ArtistAccount | null
  mode: string
  artistImageCount: number
}

export type ArtistSampleMatch = {
  name: string
  handle: string | null
  role: ArtistRole | null
  repostMatched: boolean
}

export type ArtistRecognitionReport = {
  total: number
  matched: number
  automaticArtists: number
  uniqueArtists: number
  sourceOnly: number
  manualKept: number
  examples: ArtistSampleMatch[]
}

export type MarkRepostResult = {
  config: ArtistConfig
  detail: ArtistDetail
}

export function artistName(account: ArtistAccount) {
  return account.nickname?.trim() || `@${account.handle}`
}
