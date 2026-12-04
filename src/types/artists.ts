export type ArtistRole = 'source' | 'artist'

export type ArtistRule = {
  pattern: string
  role: ArtistRole
}

export type ArtistConfig = {
  enabled: boolean
  rules: ArtistRule[]
  repostHandles: string[]
  autoSyncProfiles: boolean
}

export type ArtistAccount = {
  id: number
  handle: string
  nickname: string | null
  remoteName?: string | null
  avatarPath?: string | null
  profileSyncedAt?: number | null
  profileSyncStatus?: string | null
  isFavorite?: boolean
}

export type ArtistDirectoryItem = {
  account: ArtistAccount
  imageCount: number
  coverImagePath?: string | null
  coverThumbnailPath?: string | null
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

export type ArtistProfileSyncStatus = {
  running: boolean
  paused: boolean
  pauseReason: string | null
  totalArtists: number
  syncedArtists: number
  pendingArtists: number
  lastHandle: string | null
  lastError: string | null
}

export type RefreshArtistProfileResult = {
  account: ArtistAccount
  detail: ArtistDetail | null
}

export function artistName(account: ArtistAccount) {
  return account.nickname?.trim() || account.remoteName?.trim() || `@${account.handle}`
}
