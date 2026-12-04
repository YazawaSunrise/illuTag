import type { GalleryImage } from './gallery'

export type LibraryFolder = {
  id: number
  path: string
  addedAt: number
  lastScannedAt?: number | null
}

export type UserFolder = {
  id: number
  parentId?: number | null
  name: string
  sortOrder: number
  createdAt: number
  updatedAt: number
}

export type ImageFolderAssignment = {
  imageId: string
  folderId: number
}

export type ReferenceBoardFolder = {
  id: number
  name: string
  sortOrder: number
  createdAt: number
  updatedAt: number
}

export type ReferenceBoard = {
  id: number
  folderId?: number | null
  name: string
  sortOrder: number
  createdAt: number
  updatedAt: number
}

export type ReferenceBoardItem = {
  id: number
  boardId: number
  imageId: string
  x: number
  y: number
  width: number
  height: number
  rotation: number
  flipX: boolean
  flipY: boolean
  zIndex: number
  createdAt: number
}

export type LibraryStore = {
  folders: LibraryFolder[]
  images: GalleryImage[]
  totalImageCount: number
  largeLibraryMode: boolean
  imageOffset: number
  imageLimit: number
  userFolders: UserFolder[]
  imageFolders: ImageFolderAssignment[]
  referenceBoardFolders: ReferenceBoardFolder[]
  referenceBoards: ReferenceBoard[]
  referenceBoardItems: ReferenceBoardItem[]
}

export type GalleryImagePage = {
  images: GalleryImage[]
  totalImageCount: number
  offset: number
  limit: number
}

export type ViewMode = 'gallery' | 'settings' | 'board' | 'artists'

export type BoardWorldBounds = {
  minX: number
  minY: number
  maxX: number
  maxY: number
}
export type ClipImageDeviceStatus = {
  requestedDevice: 'cpu' | 'cuda'
  actualDevice: 'cpu' | 'cuda' | null
  fallbackReason?: string | null
}

export function formatClipImageDevice(status?: ClipImageDeviceStatus | null) {
  if (!status?.actualDevice) return ''
  const actual = status.actualDevice === 'cuda' ? 'NVIDIA GPU' : 'CPU'
  if (status.fallbackReason) return `CLIP 图片编码：${actual}（${status.fallbackReason}）`
  return `CLIP 图片编码：${actual}`
}
