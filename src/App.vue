<script setup lang="ts">
import { convertFileSrc } from '@tauri-apps/api/core'
import { open, save } from '@tauri-apps/plugin-dialog'
import Close from '@icon-park/vue-next/es/icons/Close'
import CloseSmall from '@icon-park/vue-next/es/icons/CloseSmall'
import Copy from '@icon-park/vue-next/es/icons/Copy'
import Delete from '@icon-park/vue-next/es/icons/Delete'
import Down from '@icon-park/vue-next/es/icons/Down'
import Edit from '@icon-park/vue-next/es/icons/Edit'
import Export from '@icon-park/vue-next/es/icons/Export'
import Filter from '@icon-park/vue-next/es/icons/Filter'
import FolderClose from '@icon-park/vue-next/es/icons/FolderClose'
import FolderOpen from '@icon-park/vue-next/es/icons/FolderOpen'
import FolderWithdrawal from '@icon-park/vue-next/es/icons/FolderWithdrawal'
import Inbox from '@icon-park/vue-next/es/icons/Inbox'
import Like from '@icon-park/vue-next/es/icons/Like'
import LinkOut from '@icon-park/vue-next/es/icons/LinkOut'
import ListCheckbox from '@icon-park/vue-next/es/icons/ListCheckbox'
import MoreApp from '@icon-park/vue-next/es/icons/MoreApp'
import Plus from '@icon-park/vue-next/es/icons/Plus'
import Pushpin from '@icon-park/vue-next/es/icons/Pushpin'
import Search from '@icon-park/vue-next/es/icons/Search'
import Tag from '@icon-park/vue-next/es/icons/Tag'
import Undo from '@icon-park/vue-next/es/icons/Undo'
import Up from '@icon-park/vue-next/es/icons/Up'
import UpdateRotation from '@icon-park/vue-next/es/icons/UpdateRotation'
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { useGpuRuntime } from './composables/useGpuRuntime'
import GalleryView from './components/GalleryView.vue'
import AppOverlayLayer from './components/AppOverlayLayer.vue'
import LeftSidebar from './components/LeftSidebar.vue'
import RightSidebar from './components/RightSidebar.vue'
import ReferenceBoardView from './components/ReferenceBoardView.vue'
import SettingsView from './components/SettingsView.vue'
import ArtistsView from './components/ArtistsView.vue'
import ImageArtistDetails from './components/ImageArtistDetails.vue'
import { artistName, type ArtistAccount, type ArtistConfig, type ArtistDirectoryItem } from './types/artists'
import { formatDisplayPath } from './utils/pathDisplay'
import SlideshowOverlay from './components/SlideshowOverlay.vue'
import { useAppSettings, type FolderImageDropMode } from './composables/useAppSettings'
import { useBackgroundScan } from './composables/useBackgroundScan'
import { useThumbnailGeneration } from './composables/useThumbnailGeneration'
import { useAtmosphereGeneration } from './composables/useAtmosphereGeneration'
import { useColorSignatureGeneration } from './composables/useColorSignatureGeneration'
import { useFolderManagement } from './composables/useFolderManagement'
import { useGalleryMasonry } from './composables/useGalleryMasonry'
import { useGallerySearch } from './composables/useGallerySearch'
import { useImageDragAndDrop } from './composables/useImageDragAndDrop'
import { usePreviewBoardDrag } from './composables/usePreviewBoardDrag'
import { useContextMenuState } from './composables/useContextMenuState'
import { useReferenceBoardManagement } from './composables/useReferenceBoardManagement'
import { useReferenceBoardInteraction } from './composables/useReferenceBoardInteraction'
import { useReferenceBoardClipboard } from './composables/useReferenceBoardClipboard'
import { useReferenceBoardHistory } from './composables/useReferenceBoardHistory'
import { useReferenceBoardViewport } from './composables/useReferenceBoardViewport'
import { useTagManagement } from './composables/useTagManagement'
import type { GalleryImage, GalleryLayoutItem } from './types/gallery'
import type {
  BoardWorldBounds,
  GalleryImagePage,
  LibraryStore,
  ReferenceBoard,
  ReferenceBoardItem,
  ViewMode,
} from './types/app-state'

type GalleryBrowseMode = 'default' | 'sidebar-disabled' | 'carousel'
type MigrationBackupInspection = {
  schemaVersion: number
  exportedAt: number
  appVersion: string
  folderCount: number
  imageCount: number
  userFolderCount: number
  referenceBoardCount: number
  pathStatuses: Array<{ path: string; exists: boolean }>
  frontendSettings?: {
    localStorage?: Record<string, string>
  }
}

type MigrationBackupPathMapping = {
  from: string
  to: string
}

type OrganizedExportManifest = {
  entries: Array<{
    imageId: string
    originalPath: string
    folderId: number
    folderPath: string
    exportedPath: string
  }>
}

type OrganizedExportSelection = {
  selectedFolderIds: number[] | null
  excludedFolderIds: number[] | null
}

type ClipboardWriteResult = {
  imageFormatWritten: boolean
  fileFormatWritten: boolean
  clipboardSequenceNumber?: number | null
}

type ImageProcessingFailureRecord = {
  id: number
  task: 'thumbnail' | 'wd_tagger' | 'clip_image' | string
  imageId?: string | null
  sourcePath: string
  fileName: string
  sourceFileSize?: number | null
  sourceModifiedAt?: number | null
  reason: string
  fullError: string
  updatedAt: number
}

type GithubLatestRelease = {
  tag_name?: string
  html_url?: string
  name?: string
}

type DataDirectoryInfo = {
  dataDir: string
  fallbackMessage?: string | null
  legacyDataDir?: string | null
}

const appSetupStartMs = performance.now()
console.info(`[startup-prof] App.vue setup_start_ms=${appSetupStartMs.toFixed(1)}`)

const currentAppVersion = __APP_VERSION__
const updateCheckDelayMs = 8000
const githubRepoUrl = 'https://github.com/YazawaSunrise/illuTag'
const githubLatestReleaseApiUrl = 'https://api.github.com/repos/YazawaSunrise/illuTag/releases/latest'
const expandedReferenceBoardFolderIdsStorageKey = 'illutag.expandedReferenceBoardFolderIds'
const previewReferenceBoardIdsStorageKey = 'illutag.previewReferenceBoardIds'
const lastWorkspaceStateStorageKey = 'illutag.lastWorkspaceState'
const referenceBoardMemoryStateStorageKey = 'illutag.referenceBoardMemoryState'
const autoScanOnStartupStorageKey = 'illutag.autoScanOnStartup'
const imageDragDelayMs = 120
const startupAutoScanDelayMs = 3000

type LastWorkspaceState = {
  viewMode: ViewMode
  activeReferenceBoardId: number | null
}

type ReferenceBoardViewState = {
  scale: number
  pan: { x: number; y: number }
  selectedItemId: number | null
}

type ReferenceBoardMemoryState = {
  version: 2
  activeReferenceBoardId: number | null
  boards: Record<string, ReferenceBoardViewState>
  referenceBoardSidebarsDisabled: boolean
}

type LegacyReferenceBoardMemoryState = {
  activeReferenceBoardId?: number | null
  referenceBoardScale?: number
  referenceBoardPan?: { x: number; y: number }
  selectedReferenceBoardItemId?: number | null
  referenceBoardSidebarsDisabled?: boolean
}

const initialWorkspaceState = readStoredWorkspaceState()
const initialReferenceBoardMemoryState = readStoredReferenceBoardMemoryState() ?? readLegacyReferenceBoardMemoryState()
const initialReferenceBoardId =
  initialWorkspaceState?.viewMode === 'board' && initialWorkspaceState.activeReferenceBoardId !== null
    ? initialWorkspaceState.activeReferenceBoardId
    : null
const sidebarHoverOpen = ref(false)
const rightSidebarHoverOpen = ref(false)
const viewMode = ref<ViewMode>(initialReferenceBoardId !== null ? 'board' : 'gallery')

const library = ref<LibraryStore>({
  folders: [],
  images: [],
  totalImageCount: 0,
  largeLibraryMode: false,
  imageOffset: 0,
  imageLimit: 5000,
  userFolders: [],
  imageFolders: [],
  referenceBoardFolders: [],
  referenceBoards: [],
  referenceBoardItems: [],
})
const isLoading = ref(false)
const isPickingFolder = ref(false)
const isAddingFolder = ref(false)
const statusText = ref('还没有添加图库文件夹')
const errorText = ref('')
const processingFailures = ref<ImageProcessingFailureRecord[]>([])
const galleryPageSize = 5000
const isGalleryPageLoading = ref(false)
const galleryCurrentQueryTotalCount = ref(0)
const largeLibrarySearchResultIds = ref<string[] | null>(null)
const artistConfig = ref<ArtistConfig | null>(null)
const activeArtist = ref<ArtistAccount | null>(null)
const favoriteArtistsGalleryActive = ref(false)
const isArtistFilteredGallery = computed(() => Boolean(activeArtist.value || favoriteArtistsGalleryActive.value))
const galleryUsesPages = computed(() => Boolean(isArtistFilteredGallery.value || library.value.largeLibraryMode))
const artistDirectory = ref<ArtistDirectoryItem[]>([])
const artistDirectoryLoading = ref(false)
const artistsViewInitialTab = ref<'all' | 'favorites'>('all')
const artistsDirectoryScrollTop = ref(0)
const artistsDirectorySearchQuery = ref('')
const artistsDirectorySort = ref<'fav_first' | 'count_desc' | 'name_asc'>('fav_first')
const artistGalleryReturnTarget = ref<'directory' | 'favorite_artists' | 'gallery'>('directory')
const artistReturnLabel = computed(() => {
  if (artistGalleryReturnTarget.value === 'favorite_artists') return '返回收藏画师'
  if (artistGalleryReturnTarget.value === 'gallery') return '返回图库'
  return '返回画师列表'
})
const favoritedArtistDirectoryItems = computed(() =>
  artistDirectory.value.filter((item) => Boolean(item.account.isFavorite)),
)
let galleryPageRequest = 0
let artistPageImages: LibraryStore['images'] | null = null
const updateChecking = ref(false)
const updateLatestVersion = ref('')
const updateReleaseUrl = ref('')
const updateStatusText = ref('')
const updateErrorText = ref('')
const dataDirectoryInfo = ref<DataDirectoryInfo | null>(null)
const isSelectingDataDirectory = ref(false)
const nextDataDirectoryPath = ref('')
const dataDirectorySelectionNotice = ref('')
const dataDirectorySelectionError = ref('')
const folderPathInput = ref('')
const removeFolderConfirmPath = ref<string | null>(null)
const folderImageMoveConfirmOpen = ref(false)
const folderImageMoveCancelButton = ref<HTMLButtonElement | null>(null)
const removeFromFolderConfirmState = ref<null | {
  imageId: string
  targetFolderIds: number[]
  message: string
}>(null)
const systemTrashMoveErrorMessage = ref<string | null>(null)
const activeReferenceBoardId = ref<number | null>(initialReferenceBoardId)
const isWindowMaximized = ref(false)
const isWindowAlwaysOnTop = ref(false)
const isTitlebarHovered = ref(false)
const referenceBoardSidebarsDisabled = ref(
  initialWorkspaceState?.viewMode === 'board'
    ? Boolean(initialReferenceBoardMemoryState?.referenceBoardSidebarsDisabled)
    : false,
)
const galleryBrowseMode = ref<GalleryBrowseMode>('default')
const galleryBrowseModeBeforeSlideshow = ref<GalleryBrowseMode>('default')
const slideshowOpen = ref(false)
const slideshowStartIndex = ref(0)
const boardSpaceFocusMode = ref<'item' | 'canvas'>('item')
const referenceClipboardPrepareTimer = ref<number | null>(null)
const referenceBoardMemoryState = ref<ReferenceBoardMemoryState>(
  initialReferenceBoardMemoryState ?? createEmptyReferenceBoardMemoryState(),
)
if (initialReferenceBoardMemoryState) {
  localStorage.setItem(referenceBoardMemoryStateStorageKey, JSON.stringify(referenceBoardMemoryState.value))
}
const referenceBoardMemoryPersistTimer = ref<number | null>(null)
const isRestoringReferenceBoardView = ref(false)
const importLibraryFolderPickerItemId = ref<number | null>(null)
const importLibraryFolderPickerResolve = ref<((folderId: number | null) => void) | null>(null)
const sidebarHoverCloseTimer = ref<number | null>(null)
const rightSidebarHoverCloseTimer = ref<number | null>(null)
const boardPointerUseMaxAgeMs = 5000
const sidebarPointerUseMaxAgeMs = 5000
const sidebarPreheatZoneWidth = 220
const sidebarTriggerZoneWidth = 30
const referenceBoardSidebarHoverHoldMs = 250
const sidebarHoverCloseHoldUntil = ref(0)
const isLeftSidebarPreheatActive = ref(false)
const isRightSidebarPreheatActive = ref(false)
const lastPointerPosition = ref<{ x: number; y: number; at: number } | null>(null)
const pendingWorkspaceRestore = ref<LastWorkspaceState | null>(initialWorkspaceState)
const pendingReferenceBoardMemoryRestore = ref<ReferenceBoardMemoryState | null>(initialReferenceBoardMemoryState)
const workspaceRestoreApplied = ref(false)
const settingsOpen = ref(false)
const isSettingsView = computed(() => settingsOpen.value)
watch(settingsOpen, (isOpen) => {
  if (!isOpen) folderImageMoveConfirmOpen.value = false
})
const sidebarPinnedEffective = computed(() => sidebarPinned.value)
const gallerySidebarsDisabled = computed(
  () => viewMode.value === 'gallery' && (galleryBrowseMode.value === 'sidebar-disabled' || slideshowOpen.value),
)
const isScrollableMainView = computed(() => viewMode.value === 'gallery' || viewMode.value === 'artists')
const sidebarOpen = computed(() => sidebarPinnedEffective.value || sidebarHoverOpen.value)
const galleryScrollbarActive = computed(
  () => isScrollableMainView.value && showGalleryScrollbar.value && !slideshowOpen.value,
)
const galleryScrollbarControlsRightSidebar = computed(
  () => galleryScrollbarActive.value && !gallerySidebarsDisabled.value,
)
const galleryScrollbarHidesRightSidebar = computed(
  () => galleryScrollbarControlsRightSidebar.value && galleryScrollbarSidebarMode.value === 'hidden',
)
const galleryScrollbarFixesRightSidebar = computed(
  () => galleryScrollbarControlsRightSidebar.value && galleryScrollbarSidebarMode.value === 'fixed',
)
const rightSidebarLayoutFixed = computed(() => {
  if (galleryScrollbarHidesRightSidebar.value) return false
  if (galleryScrollbarFixesRightSidebar.value) return true
  return rightSidebarPinned.value
})
const rightSidebarOpen = computed(() => {
  if (galleryScrollbarHidesRightSidebar.value) return false
  if (galleryScrollbarFixesRightSidebar.value) return true
  return rightSidebarPinned.value || rightSidebarHoverOpen.value
})
const isTitlebarPinned = computed(() => {
  if (isWindowMaximized.value) {
    return isTitlebarHovered.value
  }
  return autoHideTitlebarInWindowMode.value ? isTitlebarHovered.value : true
})
const galleryScopeTransitionKey = computed(() => {
  if (activeArtist.value) return `gallery:artist:${activeArtist.value.id}`
  if (favoriteArtistsGalleryActive.value) return 'gallery:favorite_artists'
  return `gallery:${galleryScrollScopeKeyOf(activeUserFolderId.value)}`
})
const workspaceTransitionKey = computed(() =>
  viewMode.value === 'gallery' ? galleryScopeTransitionKey.value : viewMode.value,
)
const updateAvailable = computed(
  () => Boolean(updateLatestVersion.value && updateReleaseUrl.value && compareVersions(updateLatestVersion.value, currentAppVersion) > 0),
)
const updateDisplayText = computed(() => updateErrorText.value || updateStatusText.value)

const activeReferenceBoard = computed(() =>
  library.value.referenceBoards.find((board) => board.id === activeReferenceBoardId.value) ?? null,
)

const {
  activeBoardCanvasBounds,
  boundsOfReferenceBoardItem,
  mergeBoardBounds,
  ensureBoardCanvasBoundsFor,
  syncBoardCanvasBounds,
} = useReferenceBoardViewport<LibraryStore>({
  library,
  activeReferenceBoardId,
  activeReferenceBoard,
})

const activeReferenceBoardItems = computed(() => {
  if (activeReferenceBoardId.value === null) return []
  const imagesById = new Map(library.value.images.map((image) => [image.id, image]))
  return library.value.referenceBoardItems
    .filter((item) => item.boardId === activeReferenceBoardId.value)
    .map((item) => ({ item, image: imagesById.get(item.imageId) }))
    .filter((entry): entry is { item: ReferenceBoardItem; image: GalleryImage } => Boolean(entry.image))
})

const referenceBoardCanvasMenuStyle = computed(() => {
  if (!referenceBoardCanvasMenu.value) return {}
  return {
    left: `${referenceBoardCanvasMenu.value.x}px`,
    top: `${referenceBoardCanvasMenu.value.y}px`,
  }
})

const searchPanelStyle = computed<Record<string, string>>(() => ({
  '--search-reveal': searchRevealProgress.value.toString(),
  '--search-opacity': searchRevealProgress.value.toString(),
  '--search-translate-y': `${(1 - searchRevealProgress.value) * -10}%`,
}))

const {
  sidebarPinned,
  autoHideTitlebarInWindowMode,
  rightSidebarPinned,
  autoFixRightSidebarOnPreview,
  themeMode,
  thumbnailCacheEnabled,
  showGalleryScrollbar,
  galleryScrollbarSidebarMode,
  folderImageDropMode,
  inferenceDevice,
  initAppSettingsFromStorage,
  setSidebarPinned,
  setAutoHideTitlebarInWindowMode,
  setRightSidebarPinned,
  setAutoFixRightSidebarOnPreview,
  setThemeMode,
  setThumbnailCacheEnabled,
  setShowGalleryScrollbar,
  setGalleryScrollbarSidebarMode,
  setFolderImageDropMode,
  setInferenceDevice,
} = useAppSettings()

const {
  expandedReferenceBoardFolderIds,
  dragExpandedReferenceBoardFolderIds,
  previewReferenceBoardIds,
  boardContextMenu,
  boardDraft,
  newBoardName,
  isComposingBoardName,
  renamingReferenceBoardFolderId,
  renamingReferenceBoardFolderName,
  isComposingReferenceBoardFolderRename,
  renamingReferenceBoardId,
  renamingReferenceBoardName,
  isComposingReferenceBoardRename,
  draggedReferenceBoardId,
  draggedReferenceBoardFolderId,
  referenceBoardDragOverKind,
  referenceBoardDragOverId,
  isReferencePreviewActive,
  referenceBoardPreviewBlocks,
  referenceBoardRows,
  boardContextMenuStyle,
  boardDraftStyle,
  toggleReferenceBoardFolderExpanded,
  expandReferenceBoardFolder,
  onReferenceBoardFolderRowClick,
  showReferenceBoard: showReferenceBoardBase,
  closeBoardContextMenu,
  referenceBoardIdFromPoint,
  referenceBoardFolderIdFromPoint,
  isPointInsideRightSidebarArea,
  clearDragReferenceBoardFolderCollapseTimer,
  clearDragExpandedReferenceBoardFoldersNow,
  scheduleClearDragExpandedReferenceBoardFolders,
  keepDragExpandedReferenceBoardFolder,
  clearReferenceBoardDragState,
  startReferenceBoardFolderDrag,
  startReferenceBoardDrag,
  onReferenceBoardDragOverFolder,
  onReferenceBoardDragOverBoard,
  onReferenceBoardDragOverSpace,
  dropOnReferenceBoardFolder,
  dropOnReferenceBoard,
  dropOnReferenceBoardSpace,
  endReferenceBoardDrag,
  openBoardSpaceMenu,
  openReferenceBoardFolderMenu,
  openReferenceBoardMenu,
  toggleReferenceBoardPreview,
  removeReferenceBoardPreview,
  openBoardDraft,
  closeBoardDraft,
  setNewBoardName,
  setComposingBoardName,
  commitBoardDraft,
  cancelReferenceBoardFolderRename,
  startComposingReferenceBoardFolderRename,
  endComposingReferenceBoardFolderRename,
  setRenamingReferenceBoardFolderName,
  startReferenceBoardFolderRename,
  commitReferenceBoardFolderRename,
  onReferenceBoardFolderRenameEnter,
  deleteReferenceBoardFolder,
  cancelReferenceBoardRename,
  startComposingReferenceBoardRename,
  endComposingReferenceBoardRename,
  setRenamingReferenceBoardName,
  startReferenceBoardRename,
  commitReferenceBoardRename,
  onReferenceBoardRenameEnter,
  deleteReferenceBoard,
} = useReferenceBoardManagement<LibraryStore>({
  library,
  viewMode,
  activeReferenceBoardId,
  rightSidebarPinned,
  autoFixRightSidebarOnPreview,
  ensureBoardCanvasBoundsFor,
  convertFileSrc,
  setErrorText(value) {
    errorText.value = value
  },
  formatError,
  onReferenceBoardDeleted(boardId) {
    const boards = { ...referenceBoardMemoryState.value.boards }
    delete boards[String(boardId)]
    referenceBoardMemoryState.value = { ...referenceBoardMemoryState.value, boards }
    localStorage.setItem(referenceBoardMemoryStateStorageKey, JSON.stringify(referenceBoardMemoryState.value))
  },
})

function showReferenceBoard(boardId: number, forceRestore = false) {
  const previousBoardId = activeReferenceBoardId.value
  if (viewMode.value === 'board' && previousBoardId === boardId && !forceRestore) {
    finishReferenceBoardViewTransition(previousBoardId)
    saveBoardViewState(previousBoardId, true)
    setLastActiveBoardId(previousBoardId, true)
    return
  }
  if (viewMode.value === 'board' && previousBoardId !== null && previousBoardId !== boardId) {
    finishReferenceBoardViewTransition(previousBoardId)
    saveBoardViewState(previousBoardId, true)
  } else {
    clearBoardInteraction()
    closeReferenceBoardCanvasMenu()
    lastBoardPointerWorld.value = null
  }
  selectedReferenceBoardItemId.value = null
  clearSidebarHoverCloseTimer()
  clearRightSidebarHoverCloseTimer()
  sidebarHoverCloseHoldUntil.value = performance.now() + referenceBoardSidebarHoverHoldMs
  isRestoringReferenceBoardView.value = true
  try {
    showReferenceBoardBase(boardId)
    restoreReferenceBoardMemoryStateFor(boardId)
  } finally {
    isRestoringReferenceBoardView.value = false
  }
  saveBoardViewState(boardId, true)
  setLastActiveBoardId(boardId, true)
  void nextTick().then(() => {
    recoverSidebarsFromPointerPosition()
  })
}

function finishReferenceBoardViewTransition(_boardId: number | null) {
  clearBoardInteraction()
  closeReferenceBoardCanvasMenu()
  lastBoardPointerWorld.value = null
}

function saveActiveReferenceBoardBeforeLeaving() {
  if (viewMode.value !== 'board' || activeReferenceBoardId.value === null) return
  finishReferenceBoardViewTransition(activeReferenceBoardId.value)
  saveBoardViewState(activeReferenceBoardId.value, true)
  setLastActiveBoardId(activeReferenceBoardId.value, true)
}

const {
  activeUserFolderId,
  randomGalleryVisitSerial,
  unclassifiedOnlyParentFolderId,
  newFolderName,
  folderDraft,
  isComposingFolderName,
  dragExpandedFolderIds,
  folderContextMenu,
  renamingUserFolderId,
  renamingUserFolderName,
  isComposingUserFolderRename,
  folderPointerState,
  draggedFolderId,
  folderDragOverId,
  folderTree,
  contextMenuStyle,
  folderDraftStyle,
  folderScopedImages,
  parentFoldersWithUnclassifiedImages,
  deleteUserFolder,
  openCreateFolderDraft,
  closeCreateFolderDraft,
  commitFolderDraft,
  toggleFolderExpanded,
  expandFolder,
  openFolderSectionMenu,
  openFolderMenu,
  closeFolderContextMenu,
  showAllImages,
  showRandomImages,
  showFavoriteImages,
  showUnclassifiedImages,
  showTrashImages,
  onUserFolderRowClick,
  toggleFolderUnclassifiedOnly,
  startUserFolderRename,
  setRenamingUserFolderName,
  startComposingUserFolderRename,
  endComposingUserFolderRename,
  cancelUserFolderRename,
  commitUserFolderRename,
  onUserFolderRenameEnter,
  clearFolderPress,
  startFolderPointer,
  moveFolderPointer,
  finishFolderPointer,
  folderIdFromPoint,
  folderHasChildren,
  expandedDropFolderIdsFor,
  assignImageToFolder,
} = useFolderManagement<LibraryStore>({
  library,
  viewMode,
  activeReferenceBoardId,
  onLeaveReferenceBoard: saveActiveReferenceBoardBeforeLeaving,
  setErrorText(value) {
    errorText.value = value
  },
  formatError,
  updateStatus,
  closeBoardContextMenu,
  clamp,
})

const {
  dragState,
  lastImageDragEndedAt,
  clearImagePress,
  cancelImageDrag,
  startImagePress,
  moveImageDrag,
  finishImageDrag,
} = useImageDragAndDrop<LibraryStore>({
  library,
  imageDragDelayMs,
  dragExpandedFolderIds,
  folderIdFromPoint,
  folderHasChildren,
  expandedDropFolderIdsFor,
  getMoveSourceFolderId(imageId) {
    const folderId = activeUserFolderId.value
    if (folderImageDropMode.value !== 'move' || typeof folderId !== 'number') return null
    // LibraryStore includes all direct assignments even when gallery images are paginated.
    return library.value.imageFolders.some(
      (assignment) => assignment.imageId === imageId && assignment.folderId === folderId,
    ) ? folderId : null
  },
  async dropImageIntoFolder(imageId, folderId, moveSourceFolderId) {
    if (moveSourceFolderId === null) {
      await assignImageToFolder(imageId, folderId)
      return
    }
    const { invoke } = await import('@tauri-apps/api/core')
    library.value = await invoke<LibraryStore>('move_images_to_user_folder_command', {
      imageIds: [imageId],
      fromFolderId: moveSourceFolderId,
      targetFolderId: folderId,
    })
  },
  referenceBoardIdFromPoint,
  referenceBoardFolderIdFromPoint,
  isPointInsideRightSidebarArea,
  keepDragExpandedReferenceBoardFolder,
  clearDragExpandedReferenceBoardFoldersNow,
  clearDragReferenceBoardFolderCollapseTimer,
  scheduleClearDragExpandedReferenceBoardFolders,
  dragExpandedReferenceBoardFolderIds,
  addImageToReferenceBoard,
  expandReferenceBoardFolder,
  isPointInsideExternalImageSearchDropZone,
  setExternalImageSearchFromGalleryImage: setExternalImageSearchFromGalleryDrag,
  setErrorText(value) {
    errorText.value = value
  },
  formatError,
})

const showGalleryUnclassifiedToggle = computed(() => {
  if (typeof activeUserFolderId.value !== 'number') return false
  if (!folderHasChildren(activeUserFolderId.value)) return false
  return parentFoldersWithUnclassifiedImages.value.has(activeUserFolderId.value)
})

const isGalleryUnclassifiedOnly = computed(() => {
  if (typeof activeUserFolderId.value !== 'number') return false
  return unclassifiedOnlyParentFolderId.value === activeUserFolderId.value
})

function toggleActiveFolderUnclassifiedOnly() {
  if (typeof activeUserFolderId.value !== 'number') return
  toggleFolderUnclassifiedOnly(activeUserFolderId.value)
}

const {
  imageDetailContextMenu,
  galleryImageContextMenu,
  imageDetailContextMenuStyle,
  galleryImageContextMenuStyle,
  closeImageDetailContextMenu,
  closeGalleryImageContextMenu,
  openGalleryImageMenu: openGalleryImageMenuState,
  openImageDetailMenu: openImageDetailMenuState,
} = useContextMenuState()

const {
  boardScale,
  boardPan,
  selectedReferenceBoardItemId,
  referenceBoardCanvasMenu,
  lastBoardPointerWorld,
  closeReferenceBoardCanvasMenu,
  openReferenceBoardItemMenu,
  openReferenceBoardCanvasMenu,
  getReferenceBoardViewportMetrics,
  trackBoardPointer,
  zoomReferenceBoard,
  startBoardPan,
  moveBoardInteraction,
  finishBoardInteraction,
  startBoardItemMove,
  startBoardItemResize,
  startBoardItemRotate,
  clearBoardInteraction,
} = useReferenceBoardInteraction<LibraryStore>({
  library,
  activeReferenceBoard,
  viewMode,
  ensureBoardCanvasBoundsFor,
  closeImageDetailContextMenu,
  closeGalleryImageContextMenu,
  setErrorText(value) {
    errorText.value = value
  },
  formatError,
  clamp,
  onLayoutHistory(payload) {
    pushBoardHistory({
      kind: 'layout',
      boardId: payload.boardId,
      changes: [{ itemId: payload.itemId, before: payload.before, after: payload.after }],
      selectionBefore: payload.selectionBefore,
      selectionAfter: payload.selectionAfter,
    })
  },
})

const {
  searchZhInput,
  searchZhSelected,
  searchZhSuggestions,
  searchZhOpen,
  searchEnQuery,
  searchFileNameQuery,
  searchNaturalLanguageQuery,
  searchMode,
  externalImageSearchType,
  externalImageQueryUrl,
  externalImageQueryPreviewUrl,
  externalImageQueryLabel,
  searchConfidenceMin,
  searchConfidenceMax,
  searchRunning,
  searchError,
  externalImageDeviceNotice,
  isSearchFocused,
  isSearchPointerInside,
  searchRevealMode,
  searchRevealProgress,
  visibleImages,
  activeImageDetailId,
  activeImageDetail,
  groupedImageTags,
  activeImageCustomTags,
  activeImageSupplementTags,
  setSearchPointerInside,
  setSearchFocus,
  setSearchViewportState,
  triggerSearchRevealByHotspot,
  hideSearchPanel: hideSearchPanelByState,
  setSearchZhInput,
  openSearchZhSuggestionPanel,
  closeSearchZhSuggestionPanelDeferred,
  selectSearchZhSuggestion,
  removeSearchZhSuggestion,
  setSearchEnQuery,
  setSearchFileNameQuery,
  setSearchNaturalLanguageQuery,
  setSearchMode,
  setExternalImageSearchType,
  setSearchConfidenceMin,
  setSearchConfidenceMax,
  executeGallerySearch,
  clearExternalImageSearch,
  clearAllSearchInputs,
  setExternalImageQueryUrl,
  pasteExternalImageSearchFromPasteEvent,
  setExternalImageSearchFromFile,
  setExternalImageSearchFromGalleryImage,
  selectExternalImageSearchFile,
  pasteExternalImageSearchFromClipboard,
  searchBySingleTag,
  addImageUserCustomTag,
  removeImageUserCustomTag,
  addImageUserSupplementTag,
  removeImageUserSupplementTag,
  suggestKnownAutoTagsForInput,
  findExactKnownAutoTag,
  closeImageDetail,
  openGalleryImageDetail,
} = useGallerySearch<LibraryStore>({
  getInferenceDevice: () => inferenceDevice.value,
  library,
  folderScopedImages: computed(() => {
    const images = library.value.images
    return isArtistFilteredGallery.value ? (artistPageImages === images ? images : []) : folderScopedImages.value
  }),
  activeUserFolderId,
  randomGalleryVisitSerial,
  lastImageDragEndedAt,
  formatError,
  clamp,
  toFileSrc: convertFileSrc,
  pickExternalImagePath: pickExternalImageSearchFilePath,
  getSearchScope: currentGallerySearchScopeFilter,
  getSearchCandidateImageIds: getGallerySearchScopeCandidateImageIds,
  onSearchResultImageIds: applyLargeLibrarySearchResultImageIds,
  onBeforeRunSearch() {
    scrollGalleryToTop(galleryScrollScopeKeyOf(activeUserFolderId.value))
    if (galleryUsesPages.value && library.value.images.length > galleryPageSize) {
      void resetGalleryImagePage()
    }
  },
  onOpenImageDetail() {
    imageDetailContextMenu.value = null
    resetImageDetailMediaTransform()
  },
  onCloseImageDetail() {
    imageDetailContextMenu.value = null
    resetImageDetailMediaTransform()
  },
})

const galleryLoadedImageCount = computed(() =>
  isArtistFilteredGallery.value && artistPageImages !== library.value.images ? 0 : library.value.images.length,
)
const galleryTotalImageCount = computed(() => {
  if (!galleryUsesPages.value) return visibleImages.value.length
  if (largeLibrarySearchResultIds.value) return largeLibrarySearchResultIds.value.length
  if (isArtistFilteredGallery.value) return galleryCurrentQueryTotalCount.value
  return galleryCurrentQueryTotalCount.value || library.value.totalImageCount || library.value.images.length
})
const canLoadMoreGalleryImages = computed(
  () =>
    galleryUsesPages.value &&
    !isGalleryPageLoading.value &&
    galleryLoadedImageCount.value < galleryTotalImageCount.value,
)

function currentGalleryPageQuery() {
  if (activeArtist.value) {
    return { scope: `artist:${activeArtist.value.id}`, folderId: null, unclassifiedOnlyParentFolderId: null }
  }
  if (favoriteArtistsGalleryActive.value) {
    return { scope: 'favorite_artists', folderId: null, unclassifiedOnlyParentFolderId: null }
  }
  const scope = activeUserFolderId.value
  const unclassifiedOnlyParentFolderIdForQuery =
    typeof scope === 'number' && unclassifiedOnlyParentFolderId.value === scope ? scope : null
  return {
    scope: typeof scope === 'string' ? scope : 'folder',
    folderId: typeof scope === 'number' ? scope : null,
    unclassifiedOnlyParentFolderId: unclassifiedOnlyParentFolderIdForQuery,
  }
}

async function getGallerySearchScopeCandidateImageIds() {
  if (!galleryUsesPages.value) return null
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    return await invoke<string[]>('list_gallery_image_ids_for_scope_command', currentGalleryPageQuery())
  } catch (error) {
    errorText.value = formatError(error)
    return null
  }
}

function currentGallerySearchScopeFilter() {
  return currentGalleryPageQuery()
}

function hasAnyActiveSearch() {
  return (
    searchMode.value === 'image' ||
    searchZhSelected.value.length > 0 ||
    searchEnQuery.value.trim().length > 0 ||
    searchFileNameQuery.value.trim().length > 0 ||
    searchNaturalLanguageQuery.value.trim().length > 0
  )
}

async function loadGalleryImagePage(offset: number, mode: 'replace' | 'append') {
  if (!galleryUsesPages.value || (mode === 'append' && isGalleryPageLoading.value)) return
  const request = ++galleryPageRequest
  const query = currentGalleryPageQuery()
  isGalleryPageLoading.value = true
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    const searchResultIds = largeLibrarySearchResultIds.value
    const searchPageIds = searchResultIds
      ? searchResultIds.slice(Math.max(0, offset), Math.max(0, offset) + galleryPageSize)
      : null
    const page = searchPageIds
      ? await invoke<GalleryImagePage>('list_gallery_images_by_ids_page_command', {
          imageIds: searchPageIds,
          offset: 0,
          limit: galleryPageSize,
        })
      : await invoke<GalleryImagePage>('list_gallery_images_page_command', {
          ...query,
          offset,
          limit: galleryPageSize,
        })
    if (request !== galleryPageRequest || query.scope !== currentGalleryPageQuery().scope) return
    const totalImageCount = searchResultIds ? searchResultIds.length : page.totalImageCount
    galleryCurrentQueryTotalCount.value = totalImageCount
    const existingById = new Map(library.value.images.map((image) => [image.id, image]))
    const images =
      mode === 'append'
        ? [...library.value.images, ...page.images.filter((image) => !existingById.has(image.id))]
        : page.images
    library.value = {
      ...library.value,
      images,
      totalImageCount,
      imageOffset: 0,
      imageLimit: Math.max(images.length, page.limit),
    }
    if (isArtistFilteredGallery.value) artistPageImages = library.value.images
    if (mode === 'replace') {
      scrollGalleryToTop()
    }
  } catch (error) {
    if (request === galleryPageRequest) errorText.value = formatError(error)
  } finally {
    if (request === galleryPageRequest) isGalleryPageLoading.value = false
  }
}

async function loadMoreGalleryImages() {
  await loadGalleryImagePage(galleryLoadedImageCount.value, 'append')
}

async function resetGalleryImagePage() {
  largeLibrarySearchResultIds.value = null
  await loadGalleryImagePage(0, 'replace')
}

async function applyLargeLibrarySearchResultImageIds(imageIds: string[] | null) {
  if (!galleryUsesPages.value) return
  largeLibrarySearchResultIds.value = imageIds
  if (!imageIds) {
    await loadGalleryImagePage(0, 'replace')
    return
  }
  await loadGalleryImagePage(0, 'replace')
}

async function refreshArtistSettings() {
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    const config = await invoke<ArtistConfig>('artist_settings_command')
    onArtistSettingsSaved(config)
    if (config.enabled && config.autoSyncProfiles) {
      void invoke('ensure_artist_profile_sync_command').catch(() => {})
    }
  } catch (error) {
    errorText.value = formatError(error)
  }
}

async function loadArtistDirectory(silent = false) {
  try {
    if (!silent) artistDirectoryLoading.value = true
    const { invoke } = await import('@tauri-apps/api/core')
    artistDirectory.value = await invoke<ArtistDirectoryItem[]>('list_artist_directory_command')
  } catch (error) {
    if (!silent) errorText.value = formatError(error)
  } finally {
    if (!silent) artistDirectoryLoading.value = false
  }
}

function syncArtistAccountInDirectory(updated: ArtistAccount) {
  let matched = false
  artistDirectory.value = artistDirectory.value.map((item) => {
    if (item.account.id !== updated.id) return item
    matched = true
    return { ...item, account: updated }
  })
  if (activeArtist.value?.id === updated.id) {
    activeArtist.value = updated
  }
  if (!matched) {
    void loadArtistDirectory(true)
  }
}

function onArtistSettingsSaved(config: ArtistConfig) {
  artistConfig.value = config
  if (!config.enabled) {
    leaveArtistGallery()
  } else {
    void loadArtistDirectory(true)
  }
}

function showArtistGallery(
  account: ArtistAccount,
  returnTarget?: 'directory' | 'favorite_artists' | 'gallery',
) {
  closeImageDetail()
  const resolvedTarget =
    returnTarget ??
    (favoriteArtistsGalleryActive.value
      ? 'favorite_artists'
      : activeArtist.value
        ? artistGalleryReturnTarget.value
        : 'gallery')
  artistGalleryReturnTarget.value = resolvedTarget
  if (activeArtist.value?.id === account.id && viewMode.value === 'gallery') return
  favoriteArtistsGalleryActive.value = false
  showAllImages()
  galleryCurrentQueryTotalCount.value = 0
  artistPageImages = null
  activeArtist.value = account
}

function showArtistsDirectory(tab?: 'all' | 'favorites') {
  closeSettings()
  closeImageDetail()
  saveActiveReferenceBoardBeforeLeaving()
  activeReferenceBoardId.value = null
  if (tab) {
    artistsViewInitialTab.value = tab
  }
  leaveArtistGallery()
  viewMode.value = 'artists'
  if (artistDirectory.value.length === 0 && !artistDirectoryLoading.value) {
    void loadArtistDirectory()
  }
}

function showFavoriteArtistsGallery() {
  closeSettings()
  closeImageDetail()
  if (favoriteArtistsGalleryActive.value && viewMode.value === 'gallery' && !activeArtist.value) return
  activeArtist.value = null
  showAllImages()
  galleryCurrentQueryTotalCount.value = 0
  artistPageImages = null
  favoriteArtistsGalleryActive.value = true
  void loadArtistDirectory(true)
}

async function toggleArtistFavorite(account: ArtistAccount) {
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    const updated = await invoke<ArtistAccount>('set_artist_favorite_command', {
      artistId: account.id,
      isFavorite: !account.isFavorite,
    })
    syncArtistAccountInDirectory(updated)
    if (favoriteArtistsGalleryActive.value && !activeArtist.value && viewMode.value === 'gallery') {
      await resetGalleryImagePage()
    }
  } catch (error) {
    errorText.value = formatError(error)
  }
}

function returnToArtistsDirectory() {
  if (activeArtist.value) {
    if (artistGalleryReturnTarget.value === 'favorite_artists') {
      showFavoriteArtistsGallery()
      return
    }
    if (artistGalleryReturnTarget.value === 'gallery') {
      leaveArtistGallery()
      return
    }
    showArtistsDirectory()
    return
  }
  if (favoriteArtistsGalleryActive.value) {
    showArtistsDirectory()
  }
}

function leaveArtistGallery() {
  activeArtist.value = null
  favoriteArtistsGalleryActive.value = false
}

function onArtistAssignmentChanged(renamed?: ArtistAccount) {
  if (renamed) {
    syncArtistAccountInDirectory(renamed)
  }
  void loadArtistDirectory(true)
  if (favoriteArtistsGalleryActive.value && !activeArtist.value) {
    if (!isGalleryPageLoading.value) void loadGalleryImagePage(0, 'replace')
    return
  }
  const currentId = activeArtist.value?.id
  if (renamed && renamed.id === currentId) {
    return
  }
  if (activeArtist.value) {
    clearAllSearchInputs()
    if (!isGalleryPageLoading.value) void loadGalleryImagePage(0, 'replace')
  }
}

watch(
  () => library.value.images,
  (images) => {
    if (!isArtistFilteredGallery.value || viewMode.value !== 'gallery' || images === artistPageImages) return
    if (!isGalleryPageLoading.value) void loadGalleryImagePage(0, 'replace')
  },
)

type KnownAutoTagSuggestion = {
  tagEn: string
  tagZh?: string | null
  imageCount: number
  isUserCustom?: boolean
}

const imageDetailCustomTagDraft = ref('')
const imageDetailCustomTagEditorOpen = ref(false)
const imageDetailCustomTagConflict = ref<{
  input: string
  tagEn: string
  tagZh: string | null
} | null>(null)
const imageDetailCustomTagExpandedFolderIds = ref<number[]>([])
const imageDetailCustomTagSelectedExistingTags = ref<string[]>([])
const imageDetailSupplementPickerOpen = ref(false)
const imageDetailSupplementQuery = ref('')
const imageDetailSupplementSuggestions = ref<KnownAutoTagSuggestion[]>([])
const imageDetailSupplementSuggestLoading = ref(false)
const imageDetailSupplementSuggestTimer = ref<number | null>(null)
const imageDetailSupplementSuggestRequestToken = ref(0)
const imageDetailMediaScale = ref(1)
const imageDetailMediaPan = ref({ x: 0, y: 0 })
const imageDetailMediaDrag = ref<null | {
  pointerId: number
  startX: number
  startY: number
  panX: number
  panY: number
}>(null)

const favoriteVisibleImageIds = computed(() =>
  visibleImages.value.filter((image) => image.isFavorite).map((image) => image.id),
)
const imageDetailMediaStyle = computed(() => ({
  transform: `translate3d(${imageDetailMediaPan.value.x}px, ${imageDetailMediaPan.value.y}px, 0) scale(${imageDetailMediaScale.value})`,
  cursor: imageDetailMediaScale.value > 1 ? (imageDetailMediaDrag.value ? 'grabbing' : 'grab') : 'zoom-in',
}))
const isGalleryBatchMode = ref(false)
const galleryBatchSelectedImageIds = ref<string[]>([])
type GalleryBatchActionItem = {
  key:
    | 'copy-folder'
    | 'move-folder'
    | 'add-tags'
    | 'remove-from-folder'
    | 'assign-folder'
    | 'favorite'
    | 'favorite-remove'
    | 'restore-trash'
    | 'system-trash'
    | 'trash'
  label: string
}
type PendingBatchTag =
  | {
      id: string
      kind: 'custom'
      tagText: string
      label: string
      subLabel?: string
    }
  | {
      id: string
      kind: 'supplement'
      tagEn: string
      tagZh: string | null
      label: string
      subLabel: string
    }
const batchFolderPickerModal = ref<null | { mode: 'copy' | 'move' | 'assign'; title: string; confirmLabel: string }>(null)
const batchFolderPickerTargetId = ref<number | null>(null)
const batchTagModalOpen = ref(false)
const batchTagDraft = ref('')
const batchTagSuggestions = ref<KnownAutoTagSuggestion[]>([])
const batchTagPending = ref<PendingBatchTag[]>([])
const batchTagCustomConflict = ref<{
  input: string
  tagEn: string
  tagZh: string | null
} | null>(null)
const batchTagExpandedFolderIds = ref<number[]>([])
const batchTagSuggestTimer = ref<number | null>(null)
const batchTagSuggestLoading = ref(false)
const batchTagSuggestToken = ref(0)
type FolderRuleConditionDraft = {
  id: number
  logic: 'AND' | 'OR' | 'NOT'
  source: 'danbooru' | 'custom' | 'filename'
  keyword: string
}
type FolderRuleTagGroup = {
  key: string
  title: string
  tags: string[]
}
const folderRuleEditor = ref<{
  folderId: number
  folderName: string
  conditions: FolderRuleConditionDraft[]
} | null>(null)
const folderRuleSeed = ref(1)
const folderRuleDanbooruActiveConditionId = ref<number | null>(null)
const folderRuleDanbooruSuggestions = ref<KnownAutoTagSuggestion[]>([])
const folderRuleDanbooruSuggestLoading = ref(false)
const folderRuleDanbooruSuggestTimer = ref<number | null>(null)
const folderRuleDanbooruSuggestToken = ref(0)
const batchSelectedImageIds = computed(() => Array.from(new Set(galleryBatchSelectedImageIds.value)))
const isGalleryBatchAllSelected = computed(() => {
  if (!isGalleryBatchMode.value) return false
  const visibleIds = visibleImages.value.map((image) => image.id)
  if (visibleIds.length === 0) return false
  const selected = new Set(galleryBatchSelectedImageIds.value)
  return visibleIds.every((id) => selected.has(id))
})
const galleryBatchActionLabels = computed<GalleryBatchActionItem[]>(() => {
  if (typeof activeUserFolderId.value === 'number') {
    return [
      { key: 'copy-folder', label: '复制到其他文件夹' },
      { key: 'move-folder', label: '移动到其他文件夹' },
      { key: 'add-tags', label: '添加标签' },
      { key: 'remove-from-folder', label: '从文件夹中删除' },
    ]
  }
  if (activeUserFolderId.value === 'trash') {
    return [
      { key: 'restore-trash', label: '还原' },
      { key: 'system-trash', label: '移动到系统回收站' },
    ]
  }
  if (activeUserFolderId.value === 'favorites') {
    return [
      { key: 'assign-folder', label: '归类到文件夹' },
      { key: 'add-tags', label: '添加标签' },
      { key: 'favorite-remove', label: '从我喜爱的中移除' },
      { key: 'trash', label: '移动到回收站' },
    ]
  }
  return [
    { key: 'assign-folder', label: '归类到文件夹' },
    { key: 'add-tags', label: '添加标签' },
    { key: 'favorite', label: '归类到我喜爱的' },
    { key: 'trash', label: '移动到回收站' },
  ]
})

const folderRuleCustomTagGroups = computed<FolderRuleTagGroup[]>(() => {
  const normalizeTags = (tags: string[]) =>
    Array.from(new Set(tags.map((tag) => tag.trim()).filter(Boolean))).sort((a, b) => a.localeCompare(b, 'zh-CN'))
  const groups: FolderRuleTagGroup[] = []
  for (const folder of tagManagerFolders.value) {
    const tags = normalizeTags(folder.tags)
    if (tags.length === 0) continue
    groups.push({
      key: `folder:${folder.id}`,
      title: folder.name,
      tags,
    })
  }
  const unclassified = normalizeTags(tagManagerUnclassifiedTags.value)
  if (unclassified.length > 0) {
    groups.push({
      key: 'unclassified',
      title: '未分类标签',
      tags: unclassified,
    })
  }
  return groups
})

function clearGalleryBatchSelection() {
  galleryBatchSelectedImageIds.value = []
}

function closeBatchFolderPickerModal() {
  batchFolderPickerModal.value = null
  batchFolderPickerTargetId.value = null
}

function closeBatchTagModal() {
  batchTagModalOpen.value = false
  batchTagDraft.value = ''
  batchTagSuggestions.value = []
  batchTagPending.value = []
  batchTagCustomConflict.value = null
  batchTagExpandedFolderIds.value = []
  batchTagSuggestLoading.value = false
  if (batchTagSuggestTimer.value !== null) {
    window.clearTimeout(batchTagSuggestTimer.value)
    batchTagSuggestTimer.value = null
  }
}

function enterGalleryBatchMode(seedImageId?: string) {
  isGalleryBatchMode.value = true
  if (seedImageId) {
    galleryBatchSelectedImageIds.value = [seedImageId]
    return
  }
  clearGalleryBatchSelection()
}

function exitGalleryBatchMode() {
  closeBatchFolderPickerModal()
  closeBatchTagModal()
  isGalleryBatchMode.value = false
  clearGalleryBatchSelection()
}

function toggleGalleryBatchImageSelection(imageId: string) {
  if (!isGalleryBatchMode.value) return
  const next = new Set(galleryBatchSelectedImageIds.value)
  if (next.has(imageId)) {
    next.delete(imageId)
  } else {
    next.add(imageId)
  }
  galleryBatchSelectedImageIds.value = [...next]
}

function appendGalleryBatchImageSelection(imageIds: string[]) {
  if (!isGalleryBatchMode.value || imageIds.length === 0) return
  const next = new Set(galleryBatchSelectedImageIds.value)
  for (const imageId of imageIds) {
    next.add(imageId)
  }
  galleryBatchSelectedImageIds.value = [...next]
}

function selectAllGalleryBatchImages() {
  if (!isGalleryBatchMode.value) return
  galleryBatchSelectedImageIds.value = visibleImages.value.map((image) => image.id)
}

function toggleSelectAllGalleryBatchImages() {
  if (!isGalleryBatchMode.value) return
  if (isGalleryBatchAllSelected.value) {
    clearGalleryBatchSelection()
    return
  }
  selectAllGalleryBatchImages()
}

async function runBatchAction(
  actionName: string,
  action: (imageId: string) => Promise<void>,
  options?: { clearSelection?: boolean; exitBatchMode?: boolean },
) {
  const imageIds = batchSelectedImageIds.value
  if (imageIds.length === 0) {
    errorText.value = '请先选择图片'
    return
  }
  isLoading.value = true
  let succeeded = 0
  let failed = 0
  let firstError = ''
  try {
    for (const imageId of imageIds) {
      try {
        await action(imageId)
        succeeded += 1
      } catch (error) {
        failed += 1
        if (!firstError) {
          firstError = formatError(error)
        }
      }
    }
  } finally {
    isLoading.value = false
  }

  if (failed > 0) {
    errorText.value = `${actionName}：成功 ${succeeded}，失败 ${failed}${firstError ? `，原因：${firstError}` : ''}`
  } else {
    errorText.value = ''
    statusText.value = `${actionName}完成：${succeeded} 张`
  }

  if (succeeded > 0 && options?.clearSelection !== false) {
    clearGalleryBatchSelection()
  }

  if (succeeded + failed > 0 && (options?.exitBatchMode ?? true)) {
    exitGalleryBatchMode()
  }
}

async function runBatchInvokeAction(actionName: string, invokeCall: () => Promise<LibraryStore>) {
  const imageIds = batchSelectedImageIds.value
  if (imageIds.length === 0) {
    errorText.value = '请先选择图片'
    return false
  }
  isLoading.value = true
  try {
    library.value = await invokeCall()
    errorText.value = ''
    statusText.value = `${actionName}完成：${imageIds.length} 张`
    clearGalleryBatchSelection()
    exitGalleryBatchMode()
    return true
  } catch (error) {
    errorText.value = formatError(error)
    return false
  } finally {
    isLoading.value = false
  }
}

async function runBatchFavorite() {
  const { invoke } = await import('@tauri-apps/api/core')
  await runBatchInvokeAction('加入我喜爱的', async () => {
    return invoke<LibraryStore>('set_images_favorite_command', {
      imageIds: batchSelectedImageIds.value,
      favorite: true,
    })
  })
}

async function runBatchRemoveFavorite() {
  const { invoke } = await import('@tauri-apps/api/core')
  await runBatchInvokeAction('从我喜爱的中移除', async () => {
    return invoke<LibraryStore>('set_images_favorite_command', {
      imageIds: batchSelectedImageIds.value,
      favorite: false,
    })
  })
}

async function runBatchMoveToTrash() {
  const { invoke } = await import('@tauri-apps/api/core')
  await runBatchInvokeAction('移入回收站', async () => {
    return invoke<LibraryStore>('remove_images_from_index_command', {
      imageIds: batchSelectedImageIds.value,
    })
  })
}

async function runBatchRestoreFromTrash() {
  const { invoke } = await import('@tauri-apps/api/core')
  await runBatchInvokeAction('还原', async () => {
    return invoke<LibraryStore>('restore_images_from_trash_command', {
      imageIds: batchSelectedImageIds.value,
    })
  })
}

async function runBatchMoveToSystemTrash() {
  type BatchSystemTrashResult = {
    store: LibraryStore
    movedCount: number
    failedImageIds: string[]
    firstError?: string | null
  }
  const { invoke } = await import('@tauri-apps/api/core')
  const imageIds = batchSelectedImageIds.value
  if (imageIds.length === 0) {
    errorText.value = '请先选择图片'
    return
  }
  isLoading.value = true
  try {
    const result = await invoke<BatchSystemTrashResult>('move_images_to_system_trash_command', {
      imageIds,
    })
    library.value = result.store
    const moved = result.movedCount ?? 0
    const failed = result.failedImageIds?.length ?? 0
    if (failed > 0) {
      const reason = result.firstError ? `，原因：${result.firstError}` : ''
      errorText.value = `移动到系统回收站：成功 ${moved}，失败 ${failed}${reason}`
    } else {
      errorText.value = ''
      statusText.value = `移动到系统回收站完成：${moved} 张`
    }
    if (moved > 0 || failed > 0) {
      clearGalleryBatchSelection()
      exitGalleryBatchMode()
    }
  } catch (error) {
    errorText.value = formatError(error)
  } finally {
    isLoading.value = false
  }
}

async function runBatchRemoveFromCurrentFolder() {
  if (typeof activeUserFolderId.value !== 'number') return
  const folderId = activeUserFolderId.value
  const { invoke } = await import('@tauri-apps/api/core')
  await runBatchInvokeAction('从文件夹中移除', async () => {
    return invoke<LibraryStore>('remove_images_from_user_folder_command', {
      imageIds: batchSelectedImageIds.value,
      folderId,
    })
  })
}

function openBatchFolderPicker(mode: 'copy' | 'move' | 'assign') {
  batchFolderPickerTargetId.value = null
  if (mode === 'copy') {
    batchFolderPickerModal.value = { mode, title: '复制到文件夹', confirmLabel: '复制' }
    return
  }
  if (mode === 'move') {
    batchFolderPickerModal.value = { mode, title: '移动到文件夹', confirmLabel: '移动' }
    return
  }
  batchFolderPickerModal.value = { mode, title: '归类到文件夹', confirmLabel: '归类' }
}

function onBatchFolderRowClick(folder: { id: number; hasChildren: boolean; isExpanded: boolean }) {
  batchFolderPickerTargetId.value = folder.id
  if (!folder.hasChildren) return
  toggleFolderExpanded(folder.id)
}

function isBatchFolderTargetSelected(folderId: number) {
  return batchFolderPickerTargetId.value === folderId
}

async function confirmBatchFolderAction() {
  const modal = batchFolderPickerModal.value
  const targetFolderId = batchFolderPickerTargetId.value
  if (!modal || targetFolderId === null) return
  if (modal.mode !== 'assign' && typeof activeUserFolderId.value === 'number' && activeUserFolderId.value === targetFolderId) {
    errorText.value = '目标文件夹不能与当前文件夹相同'
    return
  }

  const { invoke } = await import('@tauri-apps/api/core')
  if (modal.mode === 'copy') {
    const ok = await runBatchInvokeAction('复制到文件夹', async () => {
      return invoke<LibraryStore>('assign_images_to_user_folder_command', {
        imageIds: batchSelectedImageIds.value,
        folderId: targetFolderId,
      })
    })
    if (ok) closeBatchFolderPickerModal()
    return
  }

  if (modal.mode === 'move') {
    if (typeof activeUserFolderId.value !== 'number') {
      errorText.value = '当前不在可移动的文件夹视图'
      return
    }
    const fromFolderId = activeUserFolderId.value
    const ok = await runBatchInvokeAction('移动到文件夹', async () => {
      return invoke<LibraryStore>('move_images_to_user_folder_command', {
        imageIds: batchSelectedImageIds.value,
        fromFolderId,
        targetFolderId,
      })
    })
    if (ok) closeBatchFolderPickerModal()
    return
  }

  const ok = await runBatchInvokeAction('归类到文件夹', async () => {
    return invoke<LibraryStore>('assign_images_to_user_folder_command', {
      imageIds: batchSelectedImageIds.value,
      folderId: targetFolderId,
    })
  })
  if (ok) closeBatchFolderPickerModal()
}

async function refreshBatchTagSuggestionsNow() {
  const keyword = batchTagDraft.value.trim()
  if (!batchTagModalOpen.value || !keyword) {
    batchTagSuggestions.value = []
    batchTagSuggestLoading.value = false
    return
  }
  const token = batchTagSuggestToken.value + 1
  batchTagSuggestToken.value = token
  batchTagSuggestLoading.value = true
  try {
    const rows = await suggestKnownAutoTagsForInput(keyword, 30, { includeDictionary: true })
    if (token !== batchTagSuggestToken.value) return
    batchTagSuggestions.value = rows
  } catch (error) {
    if (token !== batchTagSuggestToken.value) return
    batchTagSuggestions.value = []
    errorText.value = formatError(error)
  } finally {
    if (token === batchTagSuggestToken.value) {
      batchTagSuggestLoading.value = false
    }
  }
}

function queueBatchTagSuggestions() {
  if (batchTagSuggestTimer.value !== null) {
    window.clearTimeout(batchTagSuggestTimer.value)
    batchTagSuggestTimer.value = null
  }
  batchTagSuggestTimer.value = window.setTimeout(() => {
    batchTagSuggestTimer.value = null
    void refreshBatchTagSuggestionsNow()
  }, 120)
}

async function openBatchTagModal() {
  batchTagModalOpen.value = true
  batchTagDraft.value = ''
  batchTagSuggestions.value = []
  batchTagPending.value = []
  batchTagExpandedFolderIds.value = []
  await reloadTagManagementState()
}

function isBatchPendingCustomTag(tagText: string) {
  const normalized = tagText.trim()
  if (!normalized) return false
  return batchTagPending.value.some((tag) => tag.kind === 'custom' && tag.tagText === normalized)
}

function isBatchPendingSupplementTag(tagEn: string) {
  const normalized = tagEn.trim().toLowerCase()
  if (!normalized) return false
  return batchTagPending.value.some((tag) => tag.kind === 'supplement' && tag.tagEn.toLowerCase() === normalized)
}

function addPendingCustomTag(tagText: string) {
  const normalized = tagText.trim()
  if (!normalized || isBatchPendingCustomTag(normalized)) return
  batchTagPending.value = [
    ...batchTagPending.value,
    {
      id: `custom:${normalized}`,
      kind: 'custom',
      tagText: normalized,
      label: normalized,
    },
  ]
}

function addPendingSupplementTag(tagEn: string, tagZh?: string | null) {
  const normalizedEn = tagEn.trim()
  if (!normalizedEn || isBatchPendingSupplementTag(normalizedEn)) return
  const normalizedZh = (tagZh ?? '').trim()
  batchTagPending.value = [
    ...batchTagPending.value,
    {
      id: `supplement:${normalizedEn.toLowerCase()}`,
      kind: 'supplement',
      tagEn: normalizedEn,
      tagZh: normalizedZh || null,
      label: normalizedZh || normalizedEn,
      subLabel: normalizedZh ? normalizedEn : '',
    },
  ]
}

function removePendingBatchTag(tagId: string) {
  batchTagPending.value = batchTagPending.value.filter((tag) => tag.id !== tagId)
}

async function addPendingCustomTagFromDraft() {
  const tagText = batchTagDraft.value.trim()
  if (!tagText) return
  try {
    const match = await findExactKnownAutoTag(tagText)
    if (match) {
      batchTagCustomConflict.value = {
        input: tagText,
        tagEn: match.tagEn,
        tagZh: match.tagZh ?? null,
      }
      return
    }
    addPendingCustomTag(tagText)
  } catch (error) {
    errorText.value = formatError(error)
  }
}

async function addPendingSupplementTagFromDraft() {
  const keyword = batchTagDraft.value.trim()
  if (!keyword) return
  try {
    const match = await findExactKnownAutoTag(keyword)
    if (!match) {
      errorText.value = '未找到对应自动标签，请从候选列表选择'
      return
    }
    addPendingSupplementTag(match.tagEn, match.tagZh ?? null)
  } catch (error) {
    errorText.value = formatError(error)
  }
}

function addPendingSupplementTagBySuggestion(suggestion: KnownAutoTagSuggestion) {
  addPendingSupplementTag(suggestion.tagEn, suggestion.tagZh ?? null)
}

function addPendingExistingTag(tagText: string) {
  addPendingCustomTag(tagText)
}

function isBatchTagFolderExpanded(folderId: number) {
  return batchTagExpandedFolderIds.value.includes(folderId)
}

function toggleBatchTagFolderExpanded(folderId: number) {
  if (isBatchTagFolderExpanded(folderId)) {
    batchTagExpandedFolderIds.value = batchTagExpandedFolderIds.value.filter((id) => id !== folderId)
    return
  }
  batchTagExpandedFolderIds.value = [...batchTagExpandedFolderIds.value, folderId]
}

function resolveBatchCustomTagConflict(action: 'supplement' | 'custom') {
  const conflict = batchTagCustomConflict.value
  if (!conflict) return
  if (action === 'supplement') {
    addPendingSupplementTag(conflict.tagEn, conflict.tagZh)
  } else {
    const input = conflict.input.trim()
    if (input) {
      const suffix = '（自定义）'
      const customText = input.endsWith(suffix) ? input : `${input}${suffix}`
      addPendingCustomTag(customText)
    }
  }
  batchTagCustomConflict.value = null
}

function isExistingTagPending(tagText: string) {
  return isBatchPendingCustomTag(tagText)
}

async function applyBatchPendingTags() {
  const pending = batchTagPending.value
  if (pending.length === 0) {
    errorText.value = '请先加入要添加的标签'
    return
  }
  const customTags = pending
    .filter((tag): tag is Extract<PendingBatchTag, { kind: 'custom' }> => tag.kind === 'custom')
    .map((tag) => tag.tagText)
  const supplementTags = pending
    .filter((tag): tag is Extract<PendingBatchTag, { kind: 'supplement' }> => tag.kind === 'supplement')
    .map((tag) => ({
      tagEn: tag.tagEn,
      tagZh: tag.tagZh ?? null,
    }))
  const { invoke } = await import('@tauri-apps/api/core')
  await runBatchInvokeAction('批量添加标签', async () => {
    return invoke<LibraryStore>('add_images_user_tags_command', {
      imageIds: batchSelectedImageIds.value,
      customTags,
      supplementTags,
    })
  })
}

function onGalleryBatchAction(actionKey: GalleryBatchActionItem['key']) {
  if (batchSelectedImageIds.value.length === 0) {
    errorText.value = '请先选择图片'
    return
  }
  if (actionKey === 'copy-folder') {
    openBatchFolderPicker('copy')
    return
  }
  if (actionKey === 'move-folder') {
    openBatchFolderPicker('move')
    return
  }
  if (actionKey === 'assign-folder') {
    openBatchFolderPicker('assign')
    return
  }
  if (actionKey === 'add-tags') {
    void openBatchTagModal()
    return
  }
  if (actionKey === 'remove-from-folder') {
    void runBatchRemoveFromCurrentFolder()
    return
  }
  if (actionKey === 'favorite') {
    void runBatchFavorite()
    return
  }
  if (actionKey === 'favorite-remove') {
    void runBatchRemoveFavorite()
    return
  }
  if (actionKey === 'restore-trash') {
    void runBatchRestoreFromTrash()
    return
  }
  if (actionKey === 'system-trash') {
    void runBatchMoveToSystemTrash()
    return
  }
  void runBatchMoveToTrash()
}

const activeTagManagerFolder = computed(() =>
  tagManagerFolders.value.find((folder) => folder.id === activeTagManagerFolderId.value) ?? null,
)

const tagManagerDraggingTagText = ref<string | null>(null)
const tagManagerDragOverFolderId = ref<number | null>(null)
const tagManagerDragOverUnclassified = ref(false)
const tagManagerTagContextMenu = ref<{ tagText: string; x: number; y: number } | null>(null)
const tagManagerFolderContextMenu = ref<{ folderId: number; x: number; y: number } | null>(null)
const tagManagerSearchQuery = ref('')
const tagManagerPoolExpanded = ref(false)
const tagManagerRenamingFolderId = ref<number | null>(null)
const tagManagerRenameDraft = ref('')
let isCancellingTagManagerRename = false
let tagManagerRenameInputEl: HTMLInputElement | null = null

function setTagManagerRenameInputRef(el: unknown) {
  tagManagerRenameInputEl = el instanceof HTMLInputElement ? el : null
}

const tagManagerTotalCount = computed(
  () =>
    tagManagerUnclassifiedTags.value.length +
    tagManagerFolders.value.reduce((sum, folder) => sum + folder.tags.length, 0),
)

const tagManagerNormalizedQuery = computed(() => tagManagerSearchQuery.value.trim().toLowerCase())

const tagManagerMainBaseTags = computed(() =>
  activeTagManagerFolder.value ? activeTagManagerFolder.value.tags : tagManagerUnclassifiedTags.value,
)

const filteredTagManagerMainTags = computed(() => {
  const query = tagManagerNormalizedQuery.value
  if (!query) return tagManagerMainBaseTags.value
  return tagManagerMainBaseTags.value.filter((tag) => tag.toLowerCase().includes(query))
})

const filteredTagManagerPoolTags = computed(() => {
  const query = tagManagerNormalizedQuery.value
  if (!query) return tagManagerUnclassifiedTags.value
  return tagManagerUnclassifiedTags.value.filter((tag) => tag.toLowerCase().includes(query))
})

const tagManagerTagContextMenuStyle = computed(() => {
  if (!tagManagerTagContextMenu.value) return {}
  const maxLeft = typeof window !== 'undefined' ? window.innerWidth - 196 : tagManagerTagContextMenu.value.x
  const maxTop = typeof window !== 'undefined' ? window.innerHeight - 64 : tagManagerTagContextMenu.value.y
  return {
    left: `${Math.max(8, Math.min(tagManagerTagContextMenu.value.x, maxLeft))}px`,
    top: `${Math.max(8, Math.min(tagManagerTagContextMenu.value.y, maxTop))}px`,
  }
})

const tagManagerFolderContextMenuStyle = computed(() => {
  if (!tagManagerFolderContextMenu.value) return {}
  const maxLeft = typeof window !== 'undefined' ? window.innerWidth - 196 : tagManagerFolderContextMenu.value.x
  const maxTop = typeof window !== 'undefined' ? window.innerHeight - 108 : tagManagerFolderContextMenu.value.y
  return {
    left: `${Math.max(8, Math.min(tagManagerFolderContextMenu.value.x, maxLeft))}px`,
    top: `${Math.max(8, Math.min(tagManagerFolderContextMenu.value.y, maxTop))}px`,
  }
})
const tagManagerDragGhostEl = ref<HTMLElement | null>(null)

function clearTagManagerDragGhost() {
  if (!tagManagerDragGhostEl.value) return
  tagManagerDragGhostEl.value.remove()
  tagManagerDragGhostEl.value = null
}

function startTagManagerTagDrag(tagText: string, event: DragEvent) {
  const normalized = tagText.trim()
  if (!normalized) return
  tagManagerDraggingTagText.value = normalized
  if (event.dataTransfer) {
    event.dataTransfer.effectAllowed = 'move'
    event.dataTransfer.setData('text/plain', normalized)

    clearTagManagerDragGhost()
    const ghost = document.createElement('span')
    ghost.className = 'tag-manager-modal__tag-chip-ghost'
    ghost.textContent = normalized
    ghost.style.position = 'fixed'
    ghost.style.left = '-9999px'
    ghost.style.top = '-9999px'
    document.body.appendChild(ghost)
    tagManagerDragGhostEl.value = ghost
    event.dataTransfer.setDragImage(ghost, Math.round(ghost.offsetWidth / 2), Math.round(ghost.offsetHeight / 2))
  }
}

function endTagManagerTagDrag() {
  clearTagManagerDragGhost()
  tagManagerDraggingTagText.value = null
  tagManagerDragOverFolderId.value = null
  tagManagerDragOverUnclassified.value = false
}

function closeTagManagerTagContextMenu() {
  tagManagerTagContextMenu.value = null
}

function closeTagManagerFolderContextMenu() {
  tagManagerFolderContextMenu.value = null
}

function openTagManagerTagContextMenu(tagText: string, event: MouseEvent) {
  const normalized = tagText.trim()
  if (!normalized) return
  event.preventDefault()
  event.stopPropagation()
  closeTagManagerFolderContextMenu()
  tagManagerTagContextMenu.value = {
    tagText: normalized,
    x: event.clientX,
    y: event.clientY,
  }
}

function openTagManagerFolderContextMenu(folderId: number, event: MouseEvent) {
  event.preventDefault()
  event.stopPropagation()
  closeTagManagerTagContextMenu()
  cancelTagManagerFolderRename()
  tagManagerFolderContextMenu.value = {
    folderId,
    x: event.clientX,
    y: event.clientY,
  }
}

async function deleteTagManagerTagFromContextMenu() {
  const current = tagManagerTagContextMenu.value
  if (!current) return
  closeTagManagerTagContextMenu()
  await deleteTagManagerTag(current.tagText)
}

async function startTagManagerFolderRename(folder: { id: number; name: string }) {
  closeTagManagerFolderContextMenu()
  isCancellingTagManagerRename = false
  tagManagerRenamingFolderId.value = folder.id
  tagManagerRenameDraft.value = folder.name
  await nextTick()
  tagManagerRenameInputEl?.focus()
  tagManagerRenameInputEl?.select()
}

async function renameTagManagerFolderFromContextMenu() {
  const current = tagManagerFolderContextMenu.value
  if (!current) return
  const folder = tagManagerFolders.value.find((item) => item.id === current.folderId)
  closeTagManagerFolderContextMenu()
  if (!folder) return
  await startTagManagerFolderRename(folder)
}

async function commitTagManagerFolderRename(folderId: number) {
  if (isCancellingTagManagerRename || tagManagerRenamingFolderId.value !== folderId) return
  const nextName = tagManagerRenameDraft.value.trim()
  const currentFolder = tagManagerFolders.value.find((item) => item.id === folderId)
  tagManagerRenamingFolderId.value = null
  tagManagerRenameDraft.value = ''
  if (!nextName || !currentFolder || nextName === currentFolder.name) return
  await renameTagManagerFolder(folderId, nextName)
}

function cancelTagManagerFolderRename() {
  isCancellingTagManagerRename = true
  tagManagerRenamingFolderId.value = null
  tagManagerRenameDraft.value = ''
}

async function deleteTagManagerFolderFromContextMenu() {
  const current = tagManagerFolderContextMenu.value
  if (!current) return
  const { folderId } = current
  closeTagManagerFolderContextMenu()
  if (tagManagerRenamingFolderId.value === folderId) {
    cancelTagManagerFolderRename()
  }
  await deleteTagManagerFolder(folderId)
}

function onTagManagerFolderDragOver(folderId: number, event: DragEvent) {
  if (!tagManagerDraggingTagText.value) return
  event.preventDefault()
  if (event.dataTransfer) event.dataTransfer.dropEffect = 'move'
  tagManagerDragOverUnclassified.value = false
  tagManagerDragOverFolderId.value = folderId
}

function onTagManagerFolderDragLeave(folderId: number) {
  if (tagManagerDragOverFolderId.value === folderId) {
    tagManagerDragOverFolderId.value = null
  }
}

async function onTagManagerFolderDrop(folderId: number, event: DragEvent) {
  event.preventDefault()
  const text = event.dataTransfer?.getData('text/plain')?.trim() ?? ''
  const tagText = text || tagManagerDraggingTagText.value || ''
  tagManagerDragOverFolderId.value = null
  if (!tagText) return
  await assignTagToFolder(tagText, folderId)
  tagManagerDraggingTagText.value = null
}

function onTagManagerUnclassifiedDragOver(event: DragEvent) {
  if (!tagManagerDraggingTagText.value) return
  event.preventDefault()
  if (event.dataTransfer) event.dataTransfer.dropEffect = 'move'
  tagManagerDragOverFolderId.value = null
  tagManagerDragOverUnclassified.value = true
}

function onTagManagerUnclassifiedDragLeave() {
  tagManagerDragOverUnclassified.value = false
}

async function onTagManagerUnclassifiedDrop(event: DragEvent) {
  event.preventDefault()
  const text = event.dataTransfer?.getData('text/plain')?.trim() ?? ''
  const tagText = text || tagManagerDraggingTagText.value || ''
  tagManagerDragOverUnclassified.value = false
  if (!tagText) return
  if (!tagManagerUnclassifiedTags.value.includes(tagText)) {
    await unassignTag(tagText)
  }
  tagManagerDraggingTagText.value = null
}

async function handleTagManagerAddTag() {
  await createTagManagerTag(activeTagManagerFolder.value ? activeTagManagerFolder.value.id : null)
}

function handleTagManagerClose() {
  closeTagManager()
  endTagManagerTagDrag()
  closeTagManagerTagContextMenu()
  closeTagManagerFolderContextMenu()
  cancelTagManagerFolderRename()
  tagManagerSearchQuery.value = ''
}

const {
  galleryEl,
  galleryScrollTop,
  renderedLayoutItems,
  masonryContentWidth,
  totalHeight,
  setGalleryElement,
  onGalleryScroll,
  onGalleryWheel,
  updateViewportSize,
  saveGalleryScrollPosition,
  restoreGalleryScrollPosition,
  scrollGalleryToTop,
} = useGalleryMasonry({
  visibleImages,
  convertFileSrc,
  clamp,
})

const artistsScrollEl = ref<HTMLElement | null>(null)
const galleryScrollbarMetricsVersion = ref(0)

function onArtistsScrollElementChange(el: HTMLElement | null) {
  artistsScrollEl.value = el
  galleryScrollbarMetricsVersion.value += 1
}

const activeScrollContainerEl = computed(() =>
  viewMode.value === 'artists' ? artistsScrollEl.value : galleryEl.value,
)
const activeScrollContainerTop = computed(() =>
  viewMode.value === 'artists' ? artistsDirectoryScrollTop.value : galleryScrollTop.value,
)

const galleryScrollableHeight = computed(() => {
  void galleryScrollbarMetricsVersion.value
  const element = activeScrollContainerEl.value
  if (!element) return 0
  return Math.max(0, element.scrollHeight - element.clientHeight)
})

const galleryScrollProgress = computed(() => {
  const maxScroll = galleryScrollableHeight.value
  if (maxScroll <= 0) return 0
  return clamp(activeScrollContainerTop.value / maxScroll, 0, 1)
})

watch(
  [totalHeight, rightSidebarLayoutFixed, galleryScrollbarActive, viewMode, artistsScrollEl],
  async () => {
    await nextTick()
    galleryScrollbarMetricsVersion.value += 1
  },
)

const galleryScrollbarThumbStyle = computed(() => {
  void galleryScrollbarMetricsVersion.value
  const element = activeScrollContainerEl.value
  if (!element || element.scrollHeight <= 0) {
    return { height: '100%', top: '0' }
  }
  const visibleRatio = clamp(element.clientHeight / element.scrollHeight, 0, 1)
  const thumbPercent = Math.max(8, visibleRatio * 100)
  const maxThumbTravel = Math.max(0, 100 - thumbPercent)
  const maxScroll = Math.max(0, element.scrollHeight - element.clientHeight)
  const offsetPercent = maxScroll > 0
    ? (activeScrollContainerTop.value / maxScroll) * maxThumbTravel
    : 0
  return {
    height: `${thumbPercent}%`,
    top: `${offsetPercent}%`,
  }
})

const galleryScrollbarDrag = ref<{
  pointerId: number
  startY: number
  startScrollTop: number
  trackHeight: number
  thumbHeight: number
} | null>(null)

function startGalleryScrollbarDrag(event: PointerEvent) {
  if (!galleryScrollbarActive.value || event.button !== 0) return
  const target = event.currentTarget
  if (!(target instanceof HTMLElement)) return
  event.preventDefault()
  const track = target.closest<HTMLElement>('.gallery-scrollbar__track') ?? target
  const thumb = track.querySelector<HTMLElement>('.gallery-scrollbar__thumb')
  galleryScrollbarDrag.value = {
    pointerId: event.pointerId,
    startY: event.clientY,
    startScrollTop: activeScrollContainerTop.value,
    trackHeight: track.clientHeight,
    thumbHeight: thumb?.clientHeight ?? 0,
  }
  target.setPointerCapture?.(event.pointerId)
}

function moveGalleryScrollbarDrag(event: PointerEvent) {
  const drag = galleryScrollbarDrag.value
  const element = activeScrollContainerEl.value
  if (!drag || drag.pointerId !== event.pointerId || !element) return
  const travel = Math.max(1, drag.trackHeight - drag.thumbHeight)
  const maxScroll = Math.max(0, element.scrollHeight - element.clientHeight)
  element.scrollTop = clamp(
    drag.startScrollTop + ((event.clientY - drag.startY) / travel) * maxScroll,
    0,
    maxScroll,
  )
}

function finishGalleryScrollbarDrag(event: PointerEvent) {
  const drag = galleryScrollbarDrag.value
  if (!drag || drag.pointerId !== event.pointerId) return
  galleryScrollbarDrag.value = null
  const target = event.currentTarget
  if (target instanceof HTMLElement) {
    target.releasePointerCapture?.(event.pointerId)
  }
}

const settingsScrollableHeight = ref(0)
const settingsScrollTop = ref(0)

function syncSettingsScrollMetricsFromElement(element: HTMLElement) {
  const maxScroll = Math.max(0, element.scrollHeight - element.clientHeight)
  settingsScrollableHeight.value = maxScroll
  settingsScrollTop.value = clamp(element.scrollTop, 0, maxScroll)
}

function onSettingsScroll(event: Event) {
  const target = event.target
  if (!(target instanceof HTMLElement)) return
  syncSettingsScrollMetricsFromElement(target)
}

function refreshSettingsScrollMetrics() {
  const element = document.querySelector<HTMLElement>('.settings')
  if (!element) {
    settingsScrollableHeight.value = 0
    settingsScrollTop.value = 0
    return
  }
  syncSettingsScrollMetricsFromElement(element)
}

const settingsScrollProgress = computed(() => {
  const maxScroll = settingsScrollableHeight.value
  if (maxScroll <= 0) return 0
  return clamp(settingsScrollTop.value / maxScroll, 0, 1)
})

const showWorkspaceScrollProgress = computed(() => {
  if (isScrollableMainView.value) return galleryScrollableHeight.value > 1
  return false
})

const workspaceScrollProgress = computed(() => {
  if (isScrollableMainView.value) return galleryScrollProgress.value
  return 0
})

const {
  autoScanOnStartup,
  isBackgroundScanRunning,
  isBackgroundScanPaused,
  scanProgressText,
  scanRecentErrors,
  lastBackgroundScanProgress,
  isNaturalLanguageScanRunning,
  isNaturalLanguageScanPaused,
  naturalLanguageScanProgressText,
  clipImageDeviceStatus,
  naturalLanguageScanRecentErrors,
  initAutoScanOnStartupFromStorage,
  setAutoScanOnStartup,
  startScanAllFolders,
  pauseScanAllFolders,
  resumeScanAllFolders,
  stopScanAllFolders,
  startNaturalLanguageScan,
  pauseNaturalLanguageScan,
  resumeNaturalLanguageScan,
  stopNaturalLanguageScan,
  startStartupCleanup,
  refreshBackgroundScanStatus,
  refreshNaturalLanguageScanStatus,
  startBackgroundScanPolling,
  stopBackgroundScanPolling,
  startAutoScanIfEnabled,
  startScanAllFoldersCollectOnly,
} = useBackgroundScan({
  getInferenceDevice: () => inferenceDevice.value,
  loadLibrary,
  formatError,
  setErrorText(value) {
    errorText.value = value
  },
  autoScanOnStartupStorageKey,
})

const {
  isThumbnailGenerationRunning,
  isThumbnailGenerationPaused,
  thumbnailProgressText,
  thumbnailProgressPercent,
  thumbnailRecentErrors,
  startThumbnailGeneration,
  pauseThumbnailGeneration,
  resumeThumbnailGeneration,
  stopThumbnailGeneration,
  clearThumbnailCache,
  rebuildThumbnailCache,
  refreshThumbnailGenerationStatus,
  startThumbnailGenerationPolling,
  stopThumbnailGenerationPolling,
} = useThumbnailGeneration({
  loadLibrary,
  formatError,
  setErrorText(value) {
    errorText.value = value
  },
})

const {
  isAtmosphereGenerationRunning,
  isAtmosphereGenerationPaused,
  atmosphereProgressText,
  atmosphereProgressPercent,
  atmosphereRecentErrors,
  startAtmosphereGeneration,
  pauseAtmosphereGeneration,
  resumeAtmosphereGeneration,
  stopAtmosphereGeneration,
  rebuildAtmosphereSignatureCache,
  refreshAtmosphereGenerationStatus,
  startAtmosphereGenerationPolling,
  stopAtmosphereGenerationPolling,
} = useAtmosphereGeneration({
  loadLibrary,
  formatError,
  setErrorText(value) {
    errorText.value = value
  },
})

const {
  isColorSignatureGenerationRunning,
  isColorSignatureGenerationPaused,
  colorSignatureProgressText,
  colorSignatureProgressPercent,
  colorSignatureRecentErrors,
  startColorSignatureGeneration,
  pauseColorSignatureGeneration,
  resumeColorSignatureGeneration,
  stopColorSignatureGeneration,
  rebuildColorSignatureCache,
  refreshColorSignatureGenerationStatus,
  startColorSignatureGenerationPolling,
  stopColorSignatureGenerationPolling,
} = useColorSignatureGeneration({
  loadLibrary,
  formatError,
  setErrorText(value) {
    errorText.value = value
  },
})

const {
  copyReferenceBoardItemToClipboard,
  pasteReferenceBoardContent,
  copyImageToSystemClipboard,
  prepareImageClipboardPayload,
  isCopying,
  buildClipboardCopyErrorText,
  clearInternalBoardCopyRefForItem,
  clearInternalBoardCopyRefForItems,
} = useReferenceBoardClipboard<LibraryStore>({
  library,
  activeReferenceBoard,
  selectedReferenceBoardItemId,
  boardPan,
  boardScale,
  lastBoardPointerWorld,
  boardPointerUseMaxAgeMs,
  closeReferenceBoardCanvasMenu,
  ensureBoardCanvasBoundsFor,
  getReferenceBoardViewportMetrics,
  setErrorText(value) {
    errorText.value = value
  },
  setStatusText(value) {
    statusText.value = value
  },
  formatError,
})

const {
  pruneBoardHistory,
  pushBoardHistory,
  collectBoardLayoutMap,
  buildBoardHistoryChanges,
  undoReferenceBoardHistory,
  redoReferenceBoardHistory,
  removeReferenceBoardItem,
  removeReferenceBoardItemsWithHistory,
} = useReferenceBoardHistory<LibraryStore>({
  library,
  activeReferenceBoardId,
  selectedReferenceBoardItemId,
  ensureBoardCanvasBoundsFor,
  clearInternalBoardCopyRefForItems,
  closeReferenceBoardCanvasMenu,
  setErrorText(value) {
    errorText.value = value
  },
  formatError,
})

const {
  previewDragOverDeleteZone,
  previewBoardItemDrag,
  previewBoardDragIconKind,
  onPreviewReferenceThumbClick,
  startPreviewBoardItemDrag,
  startPreviewBoardItemPointerDrag,
  movePreviewBoardItemPointerDrag,
  finishPreviewBoardItemPointerDrag,
  onPreviewBoardItemDragOverPreview,
  onPreviewBoardItemDragOverBoard,
  dropPreviewBoardItem,
  endPreviewBoardItemDrag,
  onGalleryPreviewBoardItemDragOver,
  onGalleryPreviewBoardItemDrop,
} = usePreviewBoardDrag<LibraryStore>({
  library,
  selectedReferenceBoardItemId,
  closeBoardContextMenu,
  clearReferenceBoardDragState,
  ensureBoardCanvasBoundsFor,
  removeReferenceBoardItemsWithHistory,
  clearInternalBoardCopyRefForItem,
  showReferenceBoard,
  setErrorText(value) {
    errorText.value = value
  },
  formatError,
})

const {
  tagManagerOpen,
  isTagManagerLoading,
  tagManagerFolders,
  activeTagManagerFolderId,
  tagManagerUnclassifiedTags,
  newTagManagerFolderName,
  newTagManagerTagText,
  openTagManager,
  closeTagManager,
  reloadTagManagementState,
  createTagManagerFolder,
  renameTagManagerFolder,
  createTagManagerTag,
  deleteTagManagerTag,
  assignTagToFolder,
  unassignTag,
  deleteTagManagerFolder,
} = useTagManagement({
  formatError,
  setErrorText(value) {
    errorText.value = value
  },
})

function normalizeVersion(value: string) {
  return value.trim().replace(/^v/i, '').split(/[+-]/)[0]
}

function compareVersions(left: string, right: string) {
  const leftParts = normalizeVersion(left).split('.').map((part) => Number.parseInt(part, 10) || 0)
  const rightParts = normalizeVersion(right).split('.').map((part) => Number.parseInt(part, 10) || 0)
  const length = Math.max(leftParts.length, rightParts.length)
  for (let index = 0; index < length; index += 1) {
    const diff = (leftParts[index] ?? 0) - (rightParts[index] ?? 0)
    if (diff !== 0) return diff
  }
  return 0
}

async function checkForUpdates(options: { silent?: boolean } = {}) {
  if (updateChecking.value) return
  updateChecking.value = true
  updateErrorText.value = ''
  if (!options.silent) {
    updateStatusText.value = '正在检查更新…'
  }
  try {
    const response = await fetch(githubLatestReleaseApiUrl, {
      headers: { Accept: 'application/vnd.github+json' },
      cache: 'no-store',
    })
    if (!response.ok) {
      throw new Error(`GitHub 返回 ${response.status}`)
    }
    const release = (await response.json()) as GithubLatestRelease
    const latestVersion = normalizeVersion(release.tag_name ?? '')
    if (!latestVersion || !release.html_url) {
      throw new Error('GitHub Release 信息不完整')
    }
    updateLatestVersion.value = latestVersion
    updateReleaseUrl.value = release.html_url
    if (compareVersions(latestVersion, currentAppVersion) > 0) {
      updateStatusText.value = `发现新版本 ${latestVersion}`
    } else if (!options.silent) {
      updateStatusText.value = `当前已是最新版本 ${currentAppVersion}`
    } else {
      updateStatusText.value = ''
    }
  } catch (error) {
    if (!options.silent) {
      updateErrorText.value = `检查更新失败：${formatError(error)}`
    }
  } finally {
    updateChecking.value = false
  }
}

async function openLatestRelease() {
  const targetUrl = updateReleaseUrl.value || githubRepoUrl
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    await invoke('open_external_url_command', { url: targetUrl })
  } catch (error) {
    errorText.value = formatError(error)
  }
}

async function refreshDataDirectoryInfo() {
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    dataDirectoryInfo.value = await invoke<DataDirectoryInfo>('data_directory_info_command')
  } catch (error) {
    errorText.value = formatError(error)
  }
}

async function openDataDirectory() {
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    await invoke('open_data_directory_command')
  } catch (error) {
    errorText.value = formatError(error)
  }
}

async function selectDataDirectory() {
  if (isSelectingDataDirectory.value) return
  isSelectingDataDirectory.value = true
  try {
    const target = await open({ title: '选择已有的 illuTag 数据目录', directory: true, multiple: false })
    if (typeof target !== 'string' || !target) return
    dataDirectorySelectionNotice.value = ''
    dataDirectorySelectionError.value = ''
    const { invoke } = await import('@tauri-apps/api/core')
    const next = await invoke<string | null>('select_data_directory_command', { targetDir: target })
    if (next === null) {
      dataDirectorySelectionNotice.value = '所选目录就是当前数据目录，未更改配置。'
      return
    }
    nextDataDirectoryPath.value = next
  } catch (error) {
    dataDirectorySelectionError.value = formatError(error)
  } finally {
    isSelectingDataDirectory.value = false
  }
}

let unlistenArtistProfileUpdated: (() => void) | null = null

onMounted(async () => {
  const mountedStart = performance.now()
  console.info(`[startup-prof] App.vue onMounted_start_ms=${mountedStart.toFixed(1)}`)
  initAppSettingsFromStorage()
  void refreshArtistSettings()
  void loadArtistDirectory(true)
  try {
    const { listen } = await import('@tauri-apps/api/event')
    unlistenArtistProfileUpdated = await listen<ArtistAccount>('artist-profile-updated', (event) => {
      syncArtistAccountInDirectory(event.payload)
    })
  } catch {
    // Non-Tauri environment fallback
  }
  void refreshGpuRuntimeStatus().catch(() => {})
  expandedReferenceBoardFolderIds.value = readStoredIdSet(expandedReferenceBoardFolderIdsStorageKey)
  previewReferenceBoardIds.value = readStoredIdSet(previewReferenceBoardIdsStorageKey)
  initAutoScanOnStartupFromStorage()
  void refreshDataDirectoryInfo()
  void loadLibrary()
  void refreshProcessingFailures()
  handleWindowResize()
  window.addEventListener('resize', handleWindowResize)
  window.addEventListener('pointermove', moveImageDrag)
  window.addEventListener('pointermove', movePreviewBoardItemPointerDrag)
  window.addEventListener('pointermove', moveFolderPointer)
  window.addEventListener('pointermove', moveBoardInteraction)
  window.addEventListener('pointermove', trackBoardPointer)
  window.addEventListener('pointermove', trackGlobalPointerPosition, { passive: true })
  window.addEventListener('pointerup', finishImageDrag)
  window.addEventListener('pointerup', finishPreviewBoardItemPointerDrag)
  window.addEventListener('pointerup', finishFolderPointer)
  window.addEventListener('pointerup', finishBoardInteraction)
  window.addEventListener('click', closeFolderContextMenu)
  window.addEventListener('click', closeBoardContextMenu)
  window.addEventListener('click', closeReferenceBoardCanvasMenu)
  window.addEventListener('click', closeImageDetailContextMenu)
  window.addEventListener('click', closeGalleryImageContextMenu)
  window.addEventListener('click', closeTagManagerTagContextMenu)
  window.addEventListener('click', closeTagManagerFolderContextMenu)
  window.addEventListener('mouseout', onWindowMouseOut)
  window.addEventListener('keydown', handleGlobalKeydown)
  void refreshBackgroundScanStatus()
  void refreshWindowAlwaysOnTop()
  startBackgroundScanPolling()
  startThumbnailGenerationPolling()
  startAtmosphereGenerationPolling()
  startColorSignatureGenerationPolling()
  void startStartupCleanup()
  if (autoScanOnStartup.value) {
    await nextTick()
    scheduleStartupAutoScanPipeline()
  }
  if (
    thumbnailCacheEnabled.value &&
    !isBackgroundScanRunning.value &&
    !autoScanOnStartup.value
  ) {
    void startThumbnailGeneration()
  }
  window.setTimeout(() => {
    void checkForUpdates({ silent: true })
  }, updateCheckDelayMs)
  console.info(`[startup-prof] App.vue onMounted_end_ms=${performance.now().toFixed(1)}`)
})

const startupAutoScanPipelineRunning = ref(false)
const startupAutoScanTimer = ref<number | null>(null)

function sleep(ms: number) {
  return new Promise<void>((resolve) => {
    window.setTimeout(resolve, ms)
  })
}

async function waitUntilIdle(refresh: () => Promise<void>, isRunning: () => boolean) {
  await refresh()
  while (isRunning()) {
    await sleep(700)
    await refresh()
  }
}

async function runStartupAutoScanPipeline() {
  await runOneClickScanPipeline(async () => await startAutoScanIfEnabled())
}

function clearStartupAutoScanTimer() {
  if (startupAutoScanTimer.value === null) return
  window.clearTimeout(startupAutoScanTimer.value)
  startupAutoScanTimer.value = null
}

function scheduleStartupAutoScanPipeline(delayMs = startupAutoScanDelayMs) {
  clearStartupAutoScanTimer()
  startupAutoScanTimer.value = window.setTimeout(() => {
    startupAutoScanTimer.value = null
    void runStartupAutoScanPipeline()
  }, Math.max(0, delayMs))
}

async function runOneClickScanPipeline(
  startCollectPhase: () => Promise<boolean>,
) {
  if (startupAutoScanPipelineRunning.value) return
  startupAutoScanPipelineRunning.value = true
  try {
    await refreshBackgroundScanStatus()
    if (isBackgroundScanRunning.value) {
      await stopScanAllFolders()
      await waitUntilIdle(refreshBackgroundScanStatus, () => isBackgroundScanRunning.value)
    }

    let started = await startCollectPhase()
    if (!started) {
      await waitUntilIdle(refreshBackgroundScanStatus, () => isBackgroundScanRunning.value)
      started = await startCollectPhase()
      if (!started) return
    }

    await waitUntilIdle(refreshBackgroundScanStatus, () => isBackgroundScanRunning.value)
    await startThumbnailGeneration()
    await waitUntilIdle(refreshThumbnailGenerationStatus, () => isThumbnailGenerationRunning.value)

    await startNaturalLanguageScan()
    await waitUntilIdle(refreshNaturalLanguageScanStatus, () => isNaturalLanguageScanRunning.value)

    await startAtmosphereGeneration()
    await waitUntilIdle(refreshAtmosphereGenerationStatus, () => isAtmosphereGenerationRunning.value)

    await startColorSignatureGeneration()
    await waitUntilIdle(refreshColorSignatureGenerationStatus, () => isColorSignatureGenerationRunning.value)

    await startScanAllFolders()
    await waitUntilIdle(refreshBackgroundScanStatus, () => isBackgroundScanRunning.value)
  } finally {
    startupAutoScanPipelineRunning.value = false
  }
}

async function runOneClickScan() {
  await runOneClickScanPipeline(async () => await startScanAllFoldersCollectOnly())
}

onUnmounted(() => {
  if (unlistenArtistProfileUpdated) {
    unlistenArtistProfileUpdated()
    unlistenArtistProfileUpdated = null
  }
  saveBoardViewState(activeReferenceBoardId.value, true)
  setLastActiveBoardId(activeReferenceBoardId.value, true)
  if (referenceBoardMemoryPersistTimer.value !== null) {
    window.clearTimeout(referenceBoardMemoryPersistTimer.value)
    referenceBoardMemoryPersistTimer.value = null
  }
  clearStartupAutoScanTimer()
  clearTagManagerDragGhost()
  clearSidebarHoverCloseTimer()
  clearRightSidebarHoverCloseTimer()
  if (referenceClipboardPrepareTimer.value !== null) {
    window.clearTimeout(referenceClipboardPrepareTimer.value)
    referenceClipboardPrepareTimer.value = null
  }
  closeFolderRuleDanbooruSuggestions()
  stopBackgroundScanPolling()
  stopThumbnailGenerationPolling()
  stopAtmosphereGenerationPolling()
  stopColorSignatureGenerationPolling()
  clearDragReferenceBoardFolderCollapseTimer()
  window.removeEventListener('resize', handleWindowResize)
  window.removeEventListener('pointermove', moveImageDrag)
  window.removeEventListener('pointermove', movePreviewBoardItemPointerDrag)
  window.removeEventListener('pointermove', moveFolderPointer)
  window.removeEventListener('pointermove', moveBoardInteraction)
  window.removeEventListener('pointermove', trackBoardPointer)
  window.removeEventListener('pointermove', trackGlobalPointerPosition)
  window.removeEventListener('pointerup', finishImageDrag)
  window.removeEventListener('pointerup', finishPreviewBoardItemPointerDrag)
  window.removeEventListener('pointerup', finishFolderPointer)
  window.removeEventListener('pointerup', finishBoardInteraction)
  window.removeEventListener('click', closeFolderContextMenu)
  window.removeEventListener('click', closeBoardContextMenu)
  window.removeEventListener('click', closeReferenceBoardCanvasMenu)
  window.removeEventListener('click', closeImageDetailContextMenu)
  window.removeEventListener('click', closeGalleryImageContextMenu)
  window.removeEventListener('click', closeTagManagerTagContextMenu)
  window.removeEventListener('click', closeTagManagerFolderContextMenu)
  window.removeEventListener('mouseout', onWindowMouseOut)
  window.removeEventListener('keydown', handleGlobalKeydown)
  closeImportLibraryFolderPicker(null)
  resetImageDetailUserTagEditor()
})

watch(sidebarPinned, async (value) => {
  if (value) sidebarHoverOpen.value = false
  await nextTick()
  updateViewportSize()
})

watch(rightSidebarPinned, async (value) => {
  if (value) rightSidebarHoverOpen.value = false
  await nextTick()
  updateViewportSize()
})

watch(gallerySidebarsDisabled, (disabled) => {
  if (!disabled) return
  sidebarHoverOpen.value = false
  rightSidebarHoverOpen.value = false
  isLeftSidebarPreheatActive.value = false
  isRightSidebarPreheatActive.value = false
  clearSidebarHoverCloseTimer()
  clearRightSidebarHoverCloseTimer()
})

watch(galleryScrollbarControlsRightSidebar, (controlled) => {
  if (!controlled) return
  rightSidebarHoverOpen.value = false
  isRightSidebarPreheatActive.value = false
  clearRightSidebarHoverCloseTimer()
})

watch(
  () => activeImageDetailId.value,
  () => {
    resetImageDetailUserTagEditor()
  },
)

watch(visibleImages, (images) => {
  if (slideshowOpen.value && images.length === 0) {
    closeGallerySlideshow()
  }
})

watch(
  () => imageDetailSupplementQuery.value,
  () => {
    if (!imageDetailSupplementPickerOpen.value) return
    queueImageDetailSupplementSuggestions()
  },
)

watch(expandedReferenceBoardFolderIds, (value) => {
  localStorage.setItem(
    expandedReferenceBoardFolderIdsStorageKey,
    JSON.stringify([...value].filter((id) => Number.isFinite(id))),
  )
})

watch(previewReferenceBoardIds, (value) => {
  localStorage.setItem(
    previewReferenceBoardIdsStorageKey,
    JSON.stringify([...value].filter((id) => Number.isFinite(id))),
  )
})

watch(
  [viewMode, activeReferenceBoardId],
  () => {
    saveLastWorkspaceState()
  },
)

watch(
  [
    boardScale,
    () => boardPan.value.x,
    () => boardPan.value.y,
    selectedReferenceBoardItemId,
  ],
  () => {
    if (viewMode.value === 'board' && !isRestoringReferenceBoardView.value) {
      saveBoardViewState(activeReferenceBoardId.value)
    }
  },
)

watch(referenceBoardSidebarsDisabled, () => {
  if (!isRestoringReferenceBoardView.value && viewMode.value === 'board') {
    setLastActiveBoardId(activeReferenceBoardId.value)
  }
})

watch(activeReferenceBoardId, () => {
  boardSpaceFocusMode.value = 'item'
  if (activeReferenceBoardId.value !== null) {
    ensureBoardCanvasBoundsFor(activeReferenceBoardId.value)
  }
})

watch(selectedReferenceBoardItemId, (itemId) => {
  boardSpaceFocusMode.value = 'item'
  if (referenceClipboardPrepareTimer.value !== null) {
    window.clearTimeout(referenceClipboardPrepareTimer.value)
    referenceClipboardPrepareTimer.value = null
  }
  if (itemId === null || viewMode.value !== 'board') return
  const item = library.value.referenceBoardItems.find((entry) => entry.id === itemId)
  if (!item) return
  referenceClipboardPrepareTimer.value = window.setTimeout(() => {
    referenceClipboardPrepareTimer.value = null
    void prepareImageClipboardPayload(item.imageId)
  }, 150)
})

watch(
  () => library.value.referenceBoards.map((board) => board.id).join(','),
  () => {
    const exists = new Set(library.value.referenceBoards.map((board) => board.id))
    pruneBoardHistory(exists)
    const next = new Set([...previewReferenceBoardIds.value].filter((id) => exists.has(id)))
    if (next.size !== previewReferenceBoardIds.value.size) {
      previewReferenceBoardIds.value = next
    }
    syncBoardCanvasBounds(exists)
    const nextBoards = Object.fromEntries(
      Object.entries(referenceBoardMemoryState.value.boards).filter(([boardId]) => exists.has(Number(boardId))),
    )
    if (Object.keys(nextBoards).length !== Object.keys(referenceBoardMemoryState.value.boards).length) {
      referenceBoardMemoryState.value = { ...referenceBoardMemoryState.value, boards: nextBoards }
      localStorage.setItem(referenceBoardMemoryStateStorageKey, JSON.stringify(referenceBoardMemoryState.value))
    }
  },
)

watch([visibleImages, sidebarPinned], async () => {
  await nextTick()
  updateViewportSize()
})

watch(batchTagDraft, () => {
  if (!batchTagModalOpen.value) return
  queueBatchTagSuggestions()
})

watch(
  [
    viewMode,
    activeUserFolderId,
    unclassifiedOnlyParentFolderId,
    () => activeArtist.value?.id,
    favoriteArtistsGalleryActive,
  ],
  async (
    [nextViewMode, nextFolderId, , nextArtistId, nextFavArtists],
    [prevViewMode, prevFolderId, , prevArtistId, prevFavArtists],
  ) => {
    const prevArtistScope = Boolean(prevArtistId || prevFavArtists)
    const nextArtistScope = Boolean(nextArtistId || nextFavArtists)
    const scopeChanged =
      prevFolderId !== nextFolderId ||
      nextArtistId !== prevArtistId ||
      prevFavArtists !== nextFavArtists
    if (prevArtistScope && !nextArtistScope && !library.value.largeLibraryMode) {
      galleryPageRequest += 1
      isGalleryPageLoading.value = false
      largeLibrarySearchResultIds.value = null
      await loadLibrary({ silent: true })
    }
    if (
      isGalleryBatchMode.value &&
      (prevViewMode !== nextViewMode || scopeChanged || nextViewMode !== 'gallery')
    ) {
      exitGalleryBatchMode()
    }

    if (nextViewMode === 'gallery' && scopeChanged) {
      clearAllSearchInputs()
    } else if (nextViewMode === 'gallery' && galleryUsesPages.value) {
      await resetGalleryImagePage()
    }

    const prevScopeKey = prevArtistId
      ? `artist:${prevArtistId}`
      : prevFavArtists
        ? 'favorite_artists'
        : galleryScrollScopeKeyOf(prevFolderId)
    const nextScopeKey = nextArtistId
      ? `artist:${nextArtistId}`
      : nextFavArtists
        ? 'favorite_artists'
        : galleryScrollScopeKeyOf(nextFolderId)

    if (prevViewMode === 'gallery') {
      saveGalleryScrollPosition(prevScopeKey)
    }

    if (nextViewMode === 'gallery') {
      restoreGalleryScrollPosition(nextScopeKey)
      await nextTick()
      updateViewportSize()
    }
  },
)

watch(thumbnailCacheEnabled, (enabled) => {
  if (!enabled) return
  if (startupAutoScanPipelineRunning.value) return
  if (isBackgroundScanRunning.value) return
  void startThumbnailGeneration()
})

watch(isBackgroundScanRunning, (running, wasRunning) => {
  if (!wasRunning || running) return
  if (startupAutoScanPipelineRunning.value) return
  if (!thumbnailCacheEnabled.value) return
  void startThumbnailGeneration()
})

watch(
  [
    isThumbnailGenerationRunning,
    isBackgroundScanRunning,
    isNaturalLanguageScanRunning,
  ],
  ([thumbnailRunning, taggingRunning, clipRunning]) => {
    if (!thumbnailRunning && !taggingRunning && !clipRunning) {
      void refreshProcessingFailures()
    }
  },
)

watch(settingsOpen, (isOpen) => {
  if (isOpen) {
    void refreshProcessingFailures()
  }
})

async function loadLibrary(options?: { silent?: boolean }) {
  const silent = Boolean(options?.silent)
  const begin = performance.now()
  let assigned = false
  console.info(`[startup-prof] loadLibrary start_ms=${begin.toFixed(1)} silent=${silent}`)
  if (!silent) {
    isLoading.value = true
    errorText.value = ''
  }

  try {
    const { invoke } = await import('@tauri-apps/api/core')
    console.info(`[startup-prof] loadLibrary invoke_start_ms=${performance.now().toFixed(1)} silent=${silent}`)
    const nextLibrary = await invoke<LibraryStore>('list_library')
    console.info(
      `[startup-prof] loadLibrary invoke_return_ms=${performance.now().toFixed(1)} silent=${silent} images=${nextLibrary.images.length}`,
    )
    library.value = nextLibrary
    galleryCurrentQueryTotalCount.value = nextLibrary.totalImageCount || nextLibrary.images.length
    assigned = true
    console.info(
      `[startup-prof] loadLibrary assigned_ms=${performance.now().toFixed(1)} silent=${silent} images=${library.value.images.length}`,
    )
    for (const board of library.value.referenceBoards) {
      ensureBoardCanvasBoundsFor(board.id)
    }
    if (
      library.value.largeLibraryMode &&
      viewMode.value === 'gallery' &&
      !isArtistFilteredGallery.value &&
      (activeUserFolderId.value !== 'all' || unclassifiedOnlyParentFolderId.value !== null)
    ) {
      await resetGalleryImagePage()
    }
    void loadArtistDirectory(true)
    restorePendingWorkspaceState()
    updateStatus()
  } catch (error) {
    if (!silent) {
      errorText.value = formatError(error)
    }
  } finally {
    console.info(
      `[startup-prof] loadLibrary total_ms=${(performance.now() - begin).toFixed(1)} silent=${silent}`,
    )
    if (!silent) {
      isLoading.value = false
    }
    if (assigned) {
      console.info(`[startup-prof] loadLibrary post_assign_before_nextTick_ms=${performance.now().toFixed(1)} silent=${silent}`)
    }
    await nextTick()
    if (assigned) {
      console.info(`[startup-prof] loadLibrary post_assign_after_nextTick_ms=${performance.now().toFixed(1)} silent=${silent}`)
    }
    updateViewportSize()
  }
}

async function refreshProcessingFailures() {
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    processingFailures.value = await invoke<ImageProcessingFailureRecord[]>(
      'list_image_processing_failures_command',
    )
  } catch {
    // Failure details must not disturb the existing task status flow.
  }
}

async function retryProcessingFailure(failureId: number) {
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    processingFailures.value = await invoke<ImageProcessingFailureRecord[]>(
      'retry_image_processing_failure_command',
      { failureId },
    )
    statusText.value = '已清除该失败记录，下次运行对应任务时会重新处理'
  } catch (error) {
    errorText.value = formatError(error)
  }
}

async function copyProcessingFailurePath(sourcePath: string) {
  try {
    await navigator.clipboard.writeText(formatDisplayPath(sourcePath))
    statusText.value = '图片路径已复制'
  } catch (error) {
    errorText.value = `复制图片路径失败：${formatError(error)}`
  }
}

async function revealProcessingFailurePath(sourcePath: string) {
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    await invoke('reveal_file_path_in_file_manager_command', { sourcePath })
  } catch (error) {
    errorText.value = formatError(error)
  }
}

async function pickFolder() {
  if (isPickingFolder.value) return
  isPickingFolder.value = true
  errorText.value = ''
  try {
    const selected = await open({
      directory: true,
      multiple: false,
      title: '选择图库文件夹',
    })

    if (typeof selected === 'string') {
      folderPathInput.value = selected
      await addFolderByPath(selected)
    }
  } finally {
    isPickingFolder.value = false
  }
}

async function pickExternalImageSearchFilePath() {
  const selected = await open({
    directory: false,
    multiple: false,
    title: '选择用于以图搜图的图片',
    filters: [
      {
        name: 'Images',
        extensions: ['png', 'jpg', 'jpeg', 'webp', 'bmp', 'gif', 'ico'],
      },
    ],
  })
  return typeof selected === 'string' ? selected : null
}

async function addFolder() {
  await addFolderByPath(folderPathInput.value)
}

async function addFolderByPath(rawFolderPath: string) {
  if (isAddingFolder.value) return
  errorText.value = ''
  const normalizedPath = rawFolderPath.trim()
  if (normalizedPath.length === 0) {
    errorText.value = '请输入图库文件夹路径'
    return
  }

  isAddingFolder.value = true
  statusText.value = '正在扫描图库...'

  try {
    const { invoke } = await import('@tauri-apps/api/core')
    library.value = await invoke<LibraryStore>('add_gallery_folder_command', {
      folderPath: normalizedPath,
    })
    folderPathInput.value = ''
    updateStatus()
  } catch (error) {
    errorText.value = formatError(error)
  } finally {
    isAddingFolder.value = false
    await nextTick()
    updateViewportSize()
  }
}

async function removeFolder(folderPath: string) {
  errorText.value = ''
  isLoading.value = true
  statusText.value = '正在移除文件夹索引...'

  try {
    const { invoke } = await import('@tauri-apps/api/core')
    library.value = await invoke<LibraryStore>('remove_gallery_folder_command', { folderPath })
    updateStatus()
  } catch (error) {
    errorText.value = formatError(error)
  } finally {
    isLoading.value = false
  }
}

function openRemoveFolderConfirm(folderPath: string) {
  removeFolderConfirmPath.value = folderPath
}

function closeRemoveFolderConfirm() {
  removeFolderConfirmPath.value = null
}

function closeRemoveFromFolderConfirm() {
  removeFromFolderConfirmState.value = null
}

function closeSystemTrashMoveErrorDialog() {
  systemTrashMoveErrorMessage.value = null
}

async function confirmRemoveFolder() {
  const folderPath = removeFolderConfirmPath.value
  if (!folderPath) return
  removeFolderConfirmPath.value = null
  await removeFolder(folderPath)
}

async function removeImageFromFolderAssignments(imageId: string, targetFolderIds: number[]) {
  if (targetFolderIds.length === 0) return
  const { invoke } = await import('@tauri-apps/api/core')
  if (targetFolderIds.length === 1) {
    library.value = await invoke<LibraryStore>('remove_image_from_user_folder_command', {
      imageId,
      folderId: targetFolderIds[0],
    })
    return
  }
  let nextLibrary: LibraryStore | null = null
  for (const folderId of targetFolderIds) {
    nextLibrary = await invoke<LibraryStore>('remove_images_from_user_folder_command', {
      imageIds: [imageId],
      folderId,
    })
  }
  if (nextLibrary) {
    library.value = nextLibrary
  }
}

async function confirmRemoveFromFolder() {
  const pending = removeFromFolderConfirmState.value
  if (!pending) return
  removeFromFolderConfirmState.value = null
  try {
    await removeImageFromFolderAssignments(pending.imageId, pending.targetFolderIds)
  } catch (error) {
    errorText.value = formatError(error)
  }
}

function isEditableKeyboardTarget(event: KeyboardEvent) {
  const target = event.target as HTMLElement | null
  if (!target) return false
  if (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement) return true
  return target.isContentEditable
}

function handleGlobalKeydown(event: KeyboardEvent) {
  if (folderImageMoveConfirmOpen.value && event.key === 'Escape') {
    event.preventDefault()
    folderImageMoveConfirmOpen.value = false
    return
  }
  if (removeFolderConfirmPath.value && event.key === 'Escape') {
    event.preventDefault()
    closeRemoveFolderConfirm()
    return
  }
  if (settingsOpen.value && event.key === 'Escape') {
    event.preventDefault()
    closeSettings()
    return
  }
  if (event.key === 'Escape') {
    closeFolderContextMenu()
    closeCreateFolderDraft()
    cancelUserFolderRename()
    closeBoardContextMenu()
    closeBoardDraft()
    cancelReferenceBoardFolderRename()
    cancelReferenceBoardRename()
    closeReferenceBoardCanvasMenu()
    closeImportLibraryFolderPicker(null)
    handleTagManagerClose()
    closeImageDetail()
    closeRemoveFromFolderConfirm()
    closeGalleryImageContextMenu()
    cancelImageDrag()
    clearFolderPress()

    folderPointerState.value = null
    draggedFolderId.value = null
    folderDragOverId.value = null
    clearBoardInteraction()
    return
  }

  if (event.isComposing || isEditableKeyboardTarget(event)) return

  if (viewMode.value === 'gallery' && (event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'v') {
    event.preventDefault()
    void pasteExternalImageSearchFromClipboard().then((ok) => {
      if (ok) void executeGallerySearch()
    })
    return
  }

  if (viewMode.value !== 'board' || !activeReferenceBoard.value) return

  if ((event.ctrlKey || event.metaKey) && !event.altKey) {
    const key = event.key.toLowerCase()
    if (key === 'z') {
      event.preventDefault()
      if (event.shiftKey) {
        void redoReferenceBoardHistory()
      } else {
        void undoReferenceBoardHistory()
      }
      return
    }
    if (key === 'y') {
      event.preventDefault()
      void redoReferenceBoardHistory()
      return
    }
  }

  if (event.code === 'Space' || event.key === ' ') {
    event.preventDefault()
    focusReferenceBoardBySpaceShortcut()
    return
  }

  if (event.key === 'Delete' && selectedReferenceBoardItemId.value !== null) {
    event.preventDefault()
    void removeReferenceBoardItem(selectedReferenceBoardItemId.value)
    return
  }

  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'c') {
    if (selectedReferenceBoardItemId.value !== null) {
      event.preventDefault()
      void copyReferenceBoardItemToClipboard(selectedReferenceBoardItemId.value)
    }
    return
  }

  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'v') {
    event.preventDefault()
    void pasteReferenceBoardContent()
  }
}

async function addImageToReferenceBoard(imageId: string, boardId: number) {
  const { invoke } = await import('@tauri-apps/api/core')
  library.value = await invoke<LibraryStore>('add_image_to_reference_board_command', {
    imageId,
    boardId,
  })
  ensureBoardCanvasBoundsFor(boardId)
}

function focusReferenceBoardBounds(bounds: BoardWorldBounds) {
  const viewport = getReferenceBoardViewportMetrics()
  if (!viewport) return false

  const width = Math.max(1, bounds.maxX - bounds.minX)
  const height = Math.max(1, bounds.maxY - bounds.minY)
  const nextScale = clamp(Math.min(viewport.width / width, viewport.height / height), 0.2, 4)
  const centerX = (bounds.minX + bounds.maxX) / 2
  const centerY = (bounds.minY + bounds.maxY) / 2
  boardScale.value = nextScale
  boardPan.value = {
    x: viewport.width / 2 - centerX * nextScale,
    y: viewport.height / 2 - centerY * nextScale,
  }
  return true
}

function focusActiveReferenceBoardCanvas() {
  if (!activeReferenceBoard.value) return false
  const items = library.value.referenceBoardItems.filter((item) => item.boardId === activeReferenceBoard.value?.id)
  if (items.length === 0) return false
  const bounds = mergeBoardBounds(items.map(boundsOfReferenceBoardItem))
  return focusReferenceBoardBounds(bounds)
}

function focusSelectedReferenceBoardItem() {
  const selectedId = selectedReferenceBoardItemId.value
  if (selectedId === null) return false
  const item = library.value.referenceBoardItems.find((entry) => entry.id === selectedId)
  if (!item) return false
  return focusReferenceBoardBounds(boundsOfReferenceBoardItem(item))
}

function focusReferenceBoardBySpaceShortcut() {
  if (boardSpaceFocusMode.value === 'item' && selectedReferenceBoardItemId.value !== null) {
    if (focusSelectedReferenceBoardItem()) {
      boardSpaceFocusMode.value = 'canvas'
      return
    }
  }
  if (focusActiveReferenceBoardCanvas()) {
    boardSpaceFocusMode.value = 'item'
  }
}

function guessImageMimeTypeFromName(fileName: string) {
  const ext = fileName.split('.').pop()?.toLowerCase() ?? ''
  if (ext === 'jpg' || ext === 'jpeg') return 'image/jpeg'
  if (ext === 'png') return 'image/png'
  if (ext === 'webp') return 'image/webp'
  if (ext === 'gif') return 'image/gif'
  if (ext === 'bmp') return 'image/bmp'
  if (ext === 'avif') return 'image/avif'
  if (ext === 'heic') return 'image/heic'
  if (ext === 'heif') return 'image/heif'
  return 'application/octet-stream'
}

function isImageDragFile(file: File) {
  if (file.type.startsWith('image/')) return true
  return guessImageMimeTypeFromName(file.name).startsWith('image/')
}

function referenceBoardWorldPointFromClient(clientX: number, clientY: number, container: HTMLElement) {
  const rect = container.getBoundingClientRect()
  return {
    x: (clientX - rect.left - boardPan.value.x) / boardScale.value,
    y: (clientY - rect.top - boardPan.value.y) / boardScale.value,
  }
}

function onReferenceBoardExternalImageDragOver(event: DragEvent) {
  if (!activeReferenceBoard.value) return
  const files = Array.from(event.dataTransfer?.files ?? [])
  const hasImage = files.some((file) => isImageDragFile(file))
  if (!hasImage) return
  if (event.dataTransfer) {
    event.dataTransfer.dropEffect = 'copy'
  }
}

async function onReferenceBoardExternalImageDrop(event: DragEvent) {
  if (!activeReferenceBoard.value) return
  const container = event.currentTarget as HTMLElement | null
  if (!container) return
  const files = Array.from(event.dataTransfer?.files ?? [])
  const imageFiles = files.filter((file) => isImageDragFile(file))
  if (imageFiles.length === 0) return

  try {
    const world = referenceBoardWorldPointFromClient(event.clientX, event.clientY, container)
    const { invoke } = await import('@tauri-apps/api/core')
    const boardId = activeReferenceBoard.value.id
    const stackOffset = 18
    const images: Array<{ imageBytes: number[]; mimeType: string }> = []
    for (const imageFile of imageFiles) {
      const mimeType =
        imageFile.type && imageFile.type.startsWith('image/')
          ? imageFile.type
          : guessImageMimeTypeFromName(imageFile.name)
      if (!mimeType.startsWith('image/')) {
        errorText.value = '仅支持拖入图片文件'
        continue
      }
      const bytes = Array.from(new Uint8Array(await imageFile.arrayBuffer()))
      images.push({
        imageBytes: bytes,
        mimeType,
      })
    }
    if (images.length === 0) return
    library.value = await invoke<LibraryStore>('paste_images_to_reference_board_command', {
      boardId,
      images,
      x: world.x,
      y: world.y,
      stackOffset,
    })
    ensureBoardCanvasBoundsFor(boardId)
  } catch (error) {
    errorText.value = formatError(error)
  }
}

async function autoArrangeActiveReferenceBoard() {
  if (!activeReferenceBoard.value) return
  const boardId = activeReferenceBoard.value.id
  const beforeMap = collectBoardLayoutMap(boardId)
  const selectionBefore = selectedReferenceBoardItemId.value
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    library.value = await invoke<LibraryStore>('auto_arrange_reference_board_command', {
      boardId,
    })
    ensureBoardCanvasBoundsFor(boardId)
    const afterMap = collectBoardLayoutMap(boardId)
    pushBoardHistory({
      kind: 'layout',
      boardId,
      changes: buildBoardHistoryChanges(beforeMap, afterMap),
      selectionBefore,
      selectionAfter: selectedReferenceBoardItemId.value,
    })
  } catch (error) {
    errorText.value = formatError(error)
  } finally {
    closeReferenceBoardCanvasMenu()
  }
}

async function importSelectedReferenceItemToLibrary(itemId: number) {
  if (!canImportReferenceBoardItemToLibrary(itemId)) {
    closeReferenceBoardCanvasMenu()
    return
  }

  closeReferenceBoardCanvasMenu()
  const folderId = await pickImportedLibraryFolderIdForImport(itemId)
  if (folderId === null) {
    return
  }

  try {
    const { invoke } = await import('@tauri-apps/api/core')
    library.value = await invoke<LibraryStore>('import_reference_board_item_to_library_command', {
      itemId,
      folderId,
    })
  } catch (error) {
    errorText.value = formatError(error)
  }
}

function canImportReferenceBoardItemToLibrary(itemId: number) {
  const boardItem = library.value.referenceBoardItems.find((item) => item.id === itemId)
  if (!boardItem) return false
  const image = library.value.images.find((item) => item.id === boardItem.imageId)
  if (!image) return false
  return image.source === 'reference'
}

function closeImportLibraryFolderPicker(selectedFolderId: number | null) {
  importLibraryFolderPickerItemId.value = null
  const resolve = importLibraryFolderPickerResolve.value
  importLibraryFolderPickerResolve.value = null
  resolve?.(selectedFolderId)
}

function openImportLibraryFolderPicker(itemId: number) {
  if (importLibraryFolderPickerResolve.value) {
    importLibraryFolderPickerResolve.value(null)
  }
  importLibraryFolderPickerItemId.value = itemId
  return new Promise<number | null>((resolve) => {
    importLibraryFolderPickerResolve.value = resolve
  })
}

async function pickImportedLibraryFolderIdForImport(itemId: number) {
  const folders = library.value.folders
  if (folders.length === 0) {
    errorText.value = '请先在设置中导入至少一个本地图库文件夹。'
    return null
  }
  return openImportLibraryFolderPicker(itemId)
}

async function exportReferenceBoardItem(itemId: number) {
  const destination = await save({
    title: '导出参考板图片',
    defaultPath: `reference-item-${itemId}.png`,
  })
  if (!destination || Array.isArray(destination)) return

  try {
    const { invoke } = await import('@tauri-apps/api/core')
    await invoke('export_reference_board_item_command', {
      itemId,
      destination,
    })
  } catch (error) {
    errorText.value = formatError(error)
  } finally {
    closeReferenceBoardCanvasMenu()
  }
}

async function flipReferenceBoardItemHorizontal(itemId: number) {
  await flipReferenceBoardItem(itemId, 'horizontal')
}

async function flipReferenceBoardItemVertical(itemId: number) {
  await flipReferenceBoardItem(itemId, 'vertical')
}

async function flipReferenceBoardItem(itemId: number, direction: 'horizontal' | 'vertical') {
  const item = library.value.referenceBoardItems.find((entry) => entry.id === itemId)
  if (!item) return
  const boardId = item.boardId
  const beforeMap = collectBoardLayoutMap(boardId)
  const selectionBefore = selectedReferenceBoardItemId.value

  const nextFlipX = direction === 'horizontal' ? !item.flipX : item.flipX
  const nextFlipY = direction === 'vertical' ? !item.flipY : item.flipY
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    library.value = await invoke<LibraryStore>('update_reference_board_item_layout_command', {
      itemId: item.id,
      x: item.x,
      y: item.y,
      width: item.width,
      height: item.height,
      rotation: item.rotation,
      flipX: nextFlipX,
      flipY: nextFlipY,
    })
    ensureBoardCanvasBoundsFor(boardId)
    const afterMap = collectBoardLayoutMap(boardId)
    pushBoardHistory({
      kind: 'layout',
      boardId,
      changes: buildBoardHistoryChanges(beforeMap, afterMap),
      selectionBefore,
      selectionAfter: selectedReferenceBoardItemId.value,
    })
  } catch (error) {
    errorText.value = formatError(error)
  } finally {
    closeReferenceBoardCanvasMenu()
  }
}

function updateStatus() {
  const imageCount = library.value.images.length
  const folderCount = library.value.folders.length
  statusText.value =
    imageCount > 0 ? `${imageCount} 张图片，来自 ${folderCount} 个图库文件夹` : '还没有添加图库文件夹'
}

function handleWindowResize() {
  updateViewportSize()
  refreshSettingsScrollMetrics()
  void refreshWindowMaximized()
}

async function refreshWindowMaximized() {
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    isWindowMaximized.value = await invoke<boolean>('window_is_maximized_command')
  } catch {
    isWindowMaximized.value = false
  }
}

async function refreshWindowAlwaysOnTop() {
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    isWindowAlwaysOnTop.value = await invoke<boolean>('window_is_always_on_top_command')
  } catch {
    isWindowAlwaysOnTop.value = false
  }
}

function showTitlebarByHotspot() {
  if (isWindowMaximized.value || autoHideTitlebarInWindowMode.value) {
    isTitlebarHovered.value = true
  }
}

function onTitlebarMouseEnter() {
  if (isWindowMaximized.value || autoHideTitlebarInWindowMode.value) {
    isTitlebarHovered.value = true
  }
}

function onTitlebarMouseLeave(event: MouseEvent) {
  if (!(isWindowMaximized.value || autoHideTitlebarInWindowMode.value)) return
  const nextTarget = event.relatedTarget
  if (!nextTarget) {
    // Keep titlebar visible when cursor leaves the app window entirely.
    return
  }
  isTitlebarHovered.value = false
}

async function minimizeWindow() {
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    await invoke('window_minimize_command')
  } catch {}
}

async function toggleWindowAlwaysOnTop() {
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    isWindowAlwaysOnTop.value = await invoke<boolean>('window_toggle_always_on_top_command')
  } catch {}
}

async function toggleWindowMaximize() {
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    const maximized = await invoke<boolean>('window_toggle_maximize_command')
    isWindowMaximized.value = maximized
    if (!maximized) {
      isTitlebarHovered.value = true
    } else if (!isTitlebarHovered.value) {
      isTitlebarHovered.value = false
    }
  } catch {}
}

async function startWindowDrag(event: PointerEvent) {
  if (event.button !== 0) return
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    await invoke('window_start_dragging_command')
  } catch {}
}

function isTitlebarControlTarget(target: EventTarget | null) {
  if (!(target instanceof Element)) return false
  return Boolean(target.closest('.app-titlebar__right, .app-titlebar__button'))
}

function onTitlebarPointerDown(event: PointerEvent) {
  if (isTitlebarControlTarget(event.target)) return
  void startWindowDrag(event)
}

function onTitlebarDoubleClick(event: MouseEvent) {
  if (event.button !== 0) return
  if (isTitlebarControlTarget(event.target)) return
  void toggleWindowMaximize()
}

async function closeWindow() {
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    await invoke('window_close_command')
    return
  } catch {}

  try {
    const { getCurrentWindow } = await import('@tauri-apps/api/window')
    await getCurrentWindow().close()
  } catch (error) {
    errorText.value = formatError(error)
  }
}

function openSidebarByHover() {
  clearSidebarHoverCloseTimer()
  if (isSettingsView.value) return
  if (gallerySidebarsDisabled.value) return
  if (viewMode.value === 'board' && referenceBoardSidebarsDisabled.value) return
  if (!sidebarPinned.value) sidebarHoverOpen.value = true
}

function openRightSidebarByHover() {
  clearRightSidebarHoverCloseTimer()
  if (gallerySidebarsDisabled.value) return
  if (galleryScrollbarControlsRightSidebar.value) return
  if (viewMode.value === 'board' && referenceBoardSidebarsDisabled.value) return
  if (!rightSidebarPinned.value) rightSidebarHoverOpen.value = true
}

function trackGlobalPointerPosition(event: PointerEvent) {
  lastPointerPosition.value = {
    x: event.clientX,
    y: event.clientY,
    at: performance.now(),
  }
  recoverSidebarsFromPointerPosition()
}

function recoverSidebarsFromPointerPosition() {
  if (isSearchFocused.value || isSearchPointerInside.value) return
  if (gallerySidebarsDisabled.value) {
    isLeftSidebarPreheatActive.value = false
    isRightSidebarPreheatActive.value = false
    return
  }
  const pointer = lastPointerPosition.value
  if (!pointer || performance.now() - pointer.at > sidebarPointerUseMaxAgeMs) return
  isLeftSidebarPreheatActive.value = isPointInsideLeftSidebarPreheatZone(pointer.x)
  isRightSidebarPreheatActive.value = isPointInsideRightSidebarPreheatZone(pointer.x)
  if (isPointInsideLeftSidebarTriggerZone(pointer.x)) {
    openSidebarByHover()
  }
  if (isPointInsideRightSidebarTriggerZone(pointer.x)) {
    if (!galleryScrollbarControlsRightSidebar.value) {
      openRightSidebarByHover()
    }
  }
}

function isPointInsideLeftSidebarPreheatZone(x: number) {
  return x >= 0 && x <= sidebarPreheatZoneWidth
}

function isPointInsideRightSidebarPreheatZone(x: number) {
  return x >= window.innerWidth - sidebarPreheatZoneWidth && x <= window.innerWidth
}

function isPointInsideLeftSidebarTriggerZone(x: number) {
  return x >= 0 && x <= sidebarTriggerZoneWidth
}

function isPointInsideRightSidebarTriggerZone(x: number) {
  return x >= window.innerWidth - sidebarTriggerZoneWidth && x <= window.innerWidth
}

function isPointInsideElement(selector: string, x: number, y: number) {
  const element = document.querySelector(selector)
  if (!(element instanceof HTMLElement)) return false
  const rect = element.getBoundingClientRect()
  if (rect.width <= 0 || rect.height <= 0) return false
  return x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.bottom
}

function isPointerInsideAnyElement(selectors: string[]) {
  const pointer = lastPointerPosition.value
  if (!pointer || performance.now() - pointer.at > sidebarPointerUseMaxAgeMs) return false
  return selectors.some((selector) => isPointInsideElement(selector, pointer.x, pointer.y))
}

function closeSidebarByHover() {
  clearSidebarHoverCloseTimer()
  sidebarHoverCloseTimer.value = window.setTimeout(() => {
    sidebarHoverCloseTimer.value = null
    if (performance.now() < sidebarHoverCloseHoldUntil.value) return
    if (
      !sidebarPinnedEffective.value &&
      !folderDraft.value &&
      !isComposingFolderName.value &&
      renamingUserFolderId.value === null &&
      !isComposingUserFolderRename.value &&
      draggedFolderId.value === null &&
      !isSidebarHoverSafeAreaActive()
    ) {
      sidebarHoverOpen.value = false
      closeFolderContextMenu()
    }
  }, 90)
}

function clearSidebarHoverCloseTimer() {
  if (sidebarHoverCloseTimer.value === null) return
  window.clearTimeout(sidebarHoverCloseTimer.value)
  sidebarHoverCloseTimer.value = null
}

function isSidebarHoverSafeAreaActive() {
  const pointer = lastPointerPosition.value
  return (
    Boolean(pointer && performance.now() - pointer.at <= sidebarPointerUseMaxAgeMs && isPointInsideLeftSidebarPreheatZone(pointer.x)) ||
    isPointerInsideAnyElement(['.sidebar', '.sidebar-hotspot'])
  )
}

function closeRightSidebarByHover() {
  if (previewBoardItemDrag.value) return
  clearRightSidebarHoverCloseTimer()
  rightSidebarHoverCloseTimer.value = window.setTimeout(() => {
    rightSidebarHoverCloseTimer.value = null
    if (performance.now() < sidebarHoverCloseHoldUntil.value) return
    if (
      !rightSidebarPinned.value &&
      !boardDraft.value &&
      !isComposingBoardName.value &&
      renamingReferenceBoardFolderId.value === null &&
      renamingReferenceBoardId.value === null &&
      !isComposingReferenceBoardFolderRename.value &&
      !isComposingReferenceBoardRename.value &&
      draggedReferenceBoardId.value === null &&
      draggedReferenceBoardFolderId.value === null &&
      !isRightSidebarHoverSafeAreaActive()
    ) {
      rightSidebarHoverOpen.value = false
      closeBoardContextMenu()
    }
  }, 90)
}

function clearRightSidebarHoverCloseTimer() {
  if (rightSidebarHoverCloseTimer.value === null) return
  window.clearTimeout(rightSidebarHoverCloseTimer.value)
  rightSidebarHoverCloseTimer.value = null
}

function isRightSidebarHoverSafeAreaActive() {
  const pointer = lastPointerPosition.value
  return (
    Boolean(pointer && performance.now() - pointer.at <= sidebarPointerUseMaxAgeMs && isPointInsideRightSidebarPreheatZone(pointer.x)) ||
    isPointerInsideAnyElement(['.right-sidebar', '.right-sidebar-hotspot'])
  )
}

function onWindowMouseOut(event: MouseEvent) {
  if (event.relatedTarget) return
  lastPointerPosition.value = null
  isLeftSidebarPreheatActive.value = false
  isRightSidebarPreheatActive.value = false
  closeSidebarByHover()
  closeRightSidebarByHover()
}

function openSettings() {
  saveActiveReferenceBoardBeforeLeaving()
  closeTagManager()
  closeTagManagerTagContextMenu()
  sidebarHoverOpen.value = false
  settingsOpen.value = true
  void refreshProcessingFailures()
  void refreshArtistSettings()
}

function closeSettings() {
  settingsOpen.value = false
  folderImageMoveConfirmOpen.value = false
}

function openTagManagerPanel() {
  saveActiveReferenceBoardBeforeLeaving()
  viewMode.value = 'gallery'
  void openTagManager()
}

function hideSearchPanel() {
  hideSearchPanelByState()
}

function setNewFolderName(value: string) {
  newFolderName.value = value
}

function setComposingFolderName(value: boolean) {
  isComposingFolderName.value = value
}

function canEditFolderRule(folderId: number) {
  const folder = folderTree.value.find((item) => item.id === folderId)
  if (!folder) return false
  return !folder.hasChildren
}

function createEmptyFolderRuleCondition(): FolderRuleConditionDraft {
  const id = folderRuleSeed.value++
  return {
    id,
    logic: 'AND',
    source: 'danbooru',
    keyword: '',
  }
}

function clearFolderRuleDanbooruSuggestionTimer() {
  if (folderRuleDanbooruSuggestTimer.value === null) return
  window.clearTimeout(folderRuleDanbooruSuggestTimer.value)
  folderRuleDanbooruSuggestTimer.value = null
}

function closeFolderRuleDanbooruSuggestions() {
  clearFolderRuleDanbooruSuggestionTimer()
  folderRuleDanbooruActiveConditionId.value = null
  folderRuleDanbooruSuggestLoading.value = false
  folderRuleDanbooruSuggestions.value = []
}

async function refreshFolderRuleDanbooruSuggestions(conditionId: number, keyword: string) {
  const normalized = keyword.trim()
  if (!normalized) {
    folderRuleDanbooruSuggestions.value = []
    folderRuleDanbooruSuggestLoading.value = false
    return
  }
  const token = folderRuleDanbooruSuggestToken.value + 1
  folderRuleDanbooruSuggestToken.value = token
  folderRuleDanbooruSuggestLoading.value = true
  try {
    const rows = await suggestKnownAutoTagsForInput(normalized, 24, { includeDictionary: true })
    if (token !== folderRuleDanbooruSuggestToken.value) return
    if (folderRuleDanbooruActiveConditionId.value !== conditionId) return
    folderRuleDanbooruSuggestions.value = rows
  } catch (error) {
    if (token !== folderRuleDanbooruSuggestToken.value) return
    folderRuleDanbooruSuggestions.value = []
    errorText.value = formatError(error)
  } finally {
    if (token === folderRuleDanbooruSuggestToken.value) {
      folderRuleDanbooruSuggestLoading.value = false
    }
  }
}

function queueFolderRuleDanbooruSuggestions(conditionId: number, keyword: string) {
  folderRuleDanbooruActiveConditionId.value = conditionId
  clearFolderRuleDanbooruSuggestionTimer()
  const normalized = keyword.trim()
  if (!normalized) {
    folderRuleDanbooruSuggestions.value = []
    folderRuleDanbooruSuggestLoading.value = false
    return
  }
  folderRuleDanbooruSuggestTimer.value = window.setTimeout(() => {
    folderRuleDanbooruSuggestTimer.value = null
    void refreshFolderRuleDanbooruSuggestions(conditionId, normalized)
  }, 120)
}

function onFolderRuleConditionSourceChange(condition: FolderRuleConditionDraft) {
  condition.keyword = ''
  if (condition.source !== 'danbooru' && folderRuleDanbooruActiveConditionId.value === condition.id) {
    closeFolderRuleDanbooruSuggestions()
  }
}

function onFolderRuleDanbooruKeywordInput(condition: FolderRuleConditionDraft, value: string) {
  condition.keyword = value.trim()
  queueFolderRuleDanbooruSuggestions(condition.id, condition.keyword)
}

function focusFolderRuleDanbooruCondition(condition: FolderRuleConditionDraft) {
  folderRuleDanbooruActiveConditionId.value = condition.id
  queueFolderRuleDanbooruSuggestions(condition.id, condition.keyword)
}

function scheduleCloseFolderRuleDanbooruSuggestions() {
  window.setTimeout(() => {
    if (!folderRuleEditor.value) return
    closeFolderRuleDanbooruSuggestions()
  }, 120)
}

function selectFolderRuleDanbooruSuggestion(condition: FolderRuleConditionDraft, suggestion: KnownAutoTagSuggestion) {
  condition.keyword = suggestion.tagEn
  closeFolderRuleDanbooruSuggestions()
}

function addFolderRuleCondition() {
  if (!folderRuleEditor.value) return
  folderRuleEditor.value = {
    ...folderRuleEditor.value,
    conditions: [
      ...folderRuleEditor.value.conditions,
      createEmptyFolderRuleCondition(),
    ],
  }
}

function removeFolderRuleCondition(conditionId: number) {
  if (!folderRuleEditor.value) return
  folderRuleEditor.value = {
    ...folderRuleEditor.value,
    conditions: folderRuleEditor.value.conditions.filter((item) => item.id !== conditionId),
  }
  if (folderRuleDanbooruActiveConditionId.value === conditionId) {
    closeFolderRuleDanbooruSuggestions()
  }
}

function closeFolderRuleEditor() {
  closeFolderRuleDanbooruSuggestions()
  folderRuleEditor.value = null
}

async function openFolderRuleEditor(folderId: number) {
  if (!canEditFolderRule(folderId)) {
    errorText.value = '仅最小层级文件夹支持编辑规则'
    closeFolderContextMenu()
    return
  }
  try {
    await reloadTagManagementState()
    const folder = folderTree.value.find((item) => item.id === folderId)
    if (!folder) return
    const { invoke } = await import('@tauri-apps/api/core')
    const raw = await invoke<Record<string, unknown> | null>('get_user_folder_rule_command', {
      folderId,
    })
    const loadedConditionsRaw = Array.isArray(raw?.conditions) ? raw?.conditions : []
    const loadedConditions = loadedConditionsRaw
      .map((item) => {
        const logicRaw = String((item as Record<string, unknown>).logic ?? 'AND').toUpperCase()
        const sourceRaw = String((item as Record<string, unknown>).source ?? 'danbooru').toLowerCase()
        const keyword = String((item as Record<string, unknown>).keyword ?? '').trim()
        const logic = logicRaw === 'OR' || logicRaw === 'NOT' ? logicRaw : 'AND'
        const source = sourceRaw === 'custom' || sourceRaw === 'filename' ? sourceRaw : 'danbooru'
        if (!keyword) return null
        return {
          id: folderRuleSeed.value++,
          logic: logic as FolderRuleConditionDraft['logic'],
          source: source as FolderRuleConditionDraft['source'],
          keyword,
        }
      })
      .filter((item): item is FolderRuleConditionDraft => Boolean(item))
    folderRuleEditor.value = {
      folderId,
      folderName: folder.name,
      conditions: loadedConditions.length > 0 ? loadedConditions : [createEmptyFolderRuleCondition()],
    }
    closeFolderContextMenu()
  } catch (error) {
    errorText.value = formatError(error)
  }
}

async function saveFolderRuleDraft(applyNow: boolean) {
  if (!folderRuleEditor.value) return
  try {
    const payload = folderRuleEditor.value.conditions.map((condition) => ({
      logic: condition.logic,
      source: condition.source,
      keyword: condition.keyword.trim(),
    }))
    const { invoke } = await import('@tauri-apps/api/core')
    library.value = await invoke<LibraryStore>('save_user_folder_rule_command', {
      folderId: folderRuleEditor.value.folderId,
      conditions: payload,
      applyNow,
    })
    statusText.value = applyNow
      ? `已保存规则并立即应用：${folderRuleEditor.value.folderName}`
      : `已保存规则：${folderRuleEditor.value.folderName}`
    closeFolderRuleEditor()
  } catch (error) {
    errorText.value = formatError(error)
  }
}

async function deleteFolderRuleDraft() {
  if (!folderRuleEditor.value) return
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    library.value = await invoke<LibraryStore>('save_user_folder_rule_command', {
      folderId: folderRuleEditor.value.folderId,
      conditions: [],
      applyNow: false,
    })
    statusText.value = `已删除规则：${folderRuleEditor.value.folderName}`
    closeFolderRuleEditor()
  } catch (error) {
    errorText.value = formatError(error)
  }
}

function openGalleryImageMenu(item: GalleryLayoutItem, event: MouseEvent) {
  openGalleryImageMenuState(item, event, closeReferenceBoardCanvasMenu)
  void prepareImageClipboardPayload(item.id)
}

function openGalleryImageDetailFromGallery(item: GalleryLayoutItem) {
  if (galleryImageContextMenu.value) {
    closeGalleryImageContextMenu()
    return
  }
  openGalleryImageDetail(item)
  void prepareImageClipboardPayload(item.id)
}

function openGalleryBatchModeFromContextMenu(imageId: string) {
  enterGalleryBatchMode(imageId)
  closeGalleryImageContextMenu()
}

function openImageDetailMenu(event: MouseEvent) {
  openImageDetailMenuState(event, Boolean(activeImageDetail.value), closeReferenceBoardCanvasMenu)
}

function resetImageDetailMediaTransform() {
  imageDetailMediaScale.value = 1
  imageDetailMediaPan.value = { x: 0, y: 0 }
  imageDetailMediaDrag.value = null
}

function zoomImageDetailMedia(event: WheelEvent) {
  if (!activeImageDetail.value) return
  event.preventDefault()
  closeImageDetailContextMenu()
  const nextScale = clamp(
    imageDetailMediaScale.value * (event.deltaY < 0 ? 1.12 : 0.88),
    1,
    8,
  )
  imageDetailMediaScale.value = nextScale
  if (nextScale === 1) {
    imageDetailMediaPan.value = { x: 0, y: 0 }
  }
}

function startImageDetailMediaDrag(event: PointerEvent) {
  if (event.button !== 0 || imageDetailMediaScale.value <= 1) return
  event.preventDefault()
  closeImageDetailContextMenu()
  imageDetailMediaDrag.value = {
    pointerId: event.pointerId,
    startX: event.clientX,
    startY: event.clientY,
    panX: imageDetailMediaPan.value.x,
    panY: imageDetailMediaPan.value.y,
  }
  ;(event.currentTarget as HTMLElement | null)?.setPointerCapture?.(event.pointerId)
}

function moveImageDetailMediaDrag(event: PointerEvent) {
  const drag = imageDetailMediaDrag.value
  if (!drag || drag.pointerId !== event.pointerId) return
  imageDetailMediaPan.value = {
    x: drag.panX + event.clientX - drag.startX,
    y: drag.panY + event.clientY - drag.startY,
  }
}

function finishImageDetailMediaDrag(event: PointerEvent) {
  const drag = imageDetailMediaDrag.value
  if (!drag || drag.pointerId !== event.pointerId) return
  imageDetailMediaDrag.value = null
  ;(event.currentTarget as HTMLElement | null)?.releasePointerCapture?.(event.pointerId)
}

async function openGalleryImageWithDefaultApp(imageId: string) {
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    await invoke('open_gallery_image_with_default_app_command', { imageId })
  } catch (error) {
    errorText.value = formatError(error)
  } finally {
    imageDetailContextMenu.value = null
    closeGalleryImageContextMenu()
  }
}

async function exportGalleryImage(imageId: string) {
  const image = library.value.images.find((entry) => entry.id === imageId)
  const destination = await save({
    title: '导出图片',
    defaultPath: image?.fileName ?? `${imageId}.png`,
  })
  if (!destination || Array.isArray(destination)) return

  try {
    const { invoke } = await import('@tauri-apps/api/core')
    await invoke('export_gallery_image_command', {
      imageId,
      destination,
    })
  } catch (error) {
    errorText.value = formatError(error)
  } finally {
    imageDetailContextMenu.value = null
    closeGalleryImageContextMenu()
  }
}

async function removeGalleryImageFromIndex(imageId: string) {
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    library.value = await invoke<LibraryStore>('remove_image_from_index_command', {
      imageId,
    })
    if (activeImageDetailId.value === imageId) {
      closeImageDetail()
    }
  } catch (error) {
    errorText.value = formatError(error)
  } finally {
    imageDetailContextMenu.value = null
    closeGalleryImageContextMenu()
  }
}

async function restoreGalleryImageFromTrash(imageId: string) {
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    library.value = await invoke<LibraryStore>('restore_image_from_trash_command', {
      imageId,
    })
    if (activeImageDetailId.value === imageId) {
      closeImageDetail()
    }
  } catch (error) {
    errorText.value = formatError(error)
  } finally {
    imageDetailContextMenu.value = null
    closeGalleryImageContextMenu()
  }
}

async function moveGalleryImageToSystemTrash(imageId: string) {
  systemTrashMoveErrorMessage.value = null
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    library.value = await invoke<LibraryStore>('move_image_to_system_trash_command', {
      imageId,
    })
    if (activeImageDetailId.value === imageId) {
      closeImageDetail()
    }
  } catch (error) {
    const message = formatError(error)
    errorText.value = message
    systemTrashMoveErrorMessage.value = message
  } finally {
    imageDetailContextMenu.value = null
    closeGalleryImageContextMenu()
  }
}

async function toggleGalleryImageFavorite(imageId: string, favorite: boolean) {
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    library.value = await invoke<LibraryStore>('toggle_image_favorite_command', {
      imageId,
      favorite,
    })
  } catch (error) {
    errorText.value = formatError(error)
  }
}

async function favoriteGalleryImageFromDetailMenu(imageId: string) {
  await toggleGalleryImageFavorite(imageId, true)
  imageDetailContextMenu.value = null
}

async function removeGalleryImageFromFolder(imageId: string) {
  if (typeof activeUserFolderId.value !== 'number') return
  try {
    const currentFolderId = activeUserFolderId.value
    const childrenByParent = new Map<number, number[]>()
    for (const folder of library.value.userFolders) {
      if (folder.parentId == null) continue
      const list = childrenByParent.get(folder.parentId) ?? []
      list.push(folder.id)
      childrenByParent.set(folder.parentId, list)
    }

    const scopedFolderIds = new Set<number>()
    const stack = [currentFolderId]
    while (stack.length > 0) {
      const folderId = stack.pop()!
      if (scopedFolderIds.has(folderId)) continue
      scopedFolderIds.add(folderId)
      for (const childId of childrenByParent.get(folderId) ?? []) {
        stack.push(childId)
      }
    }

    const assignedFolderIds = new Set(
      library.value.imageFolders
        .filter((assignment) => assignment.imageId === imageId && scopedFolderIds.has(assignment.folderId))
        .map((assignment) => assignment.folderId),
    )
    if (assignedFolderIds.size === 0) return

    const descendantFolderIds = [...assignedFolderIds].filter((folderId) => folderId !== currentFolderId)
    if (descendantFolderIds.length > 0) {
      const folderNameById = new Map(library.value.userFolders.map((folder) => [folder.id, folder.name]))
      const names = descendantFolderIds
        .map((folderId) => folderNameById.get(folderId))
        .filter((name): name is string => Boolean(name))
      const preview = names.slice(0, 3).join('、')
      const more = names.length > 3 ? ` 等${names.length}个子文件夹` : ''
      const folderText = preview || `共${descendantFolderIds.length}个子文件夹`
      removeFromFolderConfirmState.value = {
        imageId,
        targetFolderIds: [...assignedFolderIds],
        message: `此操作将从子文件夹 ${folderText}${more} 中移除该图片，是否继续？`,
      }
      return
    }

    await removeImageFromFolderAssignments(imageId, [...assignedFolderIds])
  } catch (error) {
    errorText.value = formatError(error)
  } finally {
    imageDetailContextMenu.value = null
    closeGalleryImageContextMenu()
  }
}

async function copyGalleryImageToClipboard(imageId: string) {
  closeGalleryImageContextMenu()
  if (isCopying.value) return
  try {
    const result = await copyImageToSystemClipboard(imageId)
    if (!result.fileFormatWritten) {
      statusText.value = '图片已复制，但文件复制格式写入失败'
    }
  } catch (error) {
    errorText.value = buildClipboardCopyErrorText(error, '图库复制')
  }
}

async function revealGalleryImageInFileManager(imageId: string) {
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    await invoke('reveal_gallery_image_in_file_manager_command', { imageId })
  } catch (error) {
    errorText.value = formatError(error)
  } finally {
    closeGalleryImageContextMenu()
  }
}

function resetImageDetailUserTagEditor() {
  imageDetailCustomTagDraft.value = ''
  imageDetailCustomTagEditorOpen.value = false
  imageDetailCustomTagConflict.value = null
  imageDetailCustomTagExpandedFolderIds.value = []
  imageDetailCustomTagSelectedExistingTags.value = []
  imageDetailSupplementPickerOpen.value = false
  imageDetailSupplementQuery.value = ''
  imageDetailSupplementSuggestions.value = []
  imageDetailSupplementSuggestLoading.value = false
  if (imageDetailSupplementSuggestTimer.value !== null) {
    window.clearTimeout(imageDetailSupplementSuggestTimer.value)
    imageDetailSupplementSuggestTimer.value = null
  }
}

function openImageDetailCustomTagEditor() {
  imageDetailCustomTagEditorOpen.value = true
  imageDetailCustomTagDraft.value = ''
  imageDetailCustomTagExpandedFolderIds.value = []
  imageDetailCustomTagSelectedExistingTags.value = []
  void reloadTagManagementState()
}

function cancelImageDetailCustomTagEditor() {
  imageDetailCustomTagEditorOpen.value = false
  imageDetailCustomTagDraft.value = ''
  imageDetailCustomTagExpandedFolderIds.value = []
  imageDetailCustomTagSelectedExistingTags.value = []
}

function isImageDetailTagFolderExpanded(folderId: number) {
  return imageDetailCustomTagExpandedFolderIds.value.includes(folderId)
}

function toggleImageDetailTagFolderExpanded(folderId: number) {
  if (isImageDetailTagFolderExpanded(folderId)) {
    imageDetailCustomTagExpandedFolderIds.value = imageDetailCustomTagExpandedFolderIds.value.filter((id) => id !== folderId)
    return
  }
  imageDetailCustomTagExpandedFolderIds.value = [...imageDetailCustomTagExpandedFolderIds.value, folderId]
}

function isImageDetailExistingTagSelected(tagText: string) {
  return imageDetailCustomTagSelectedExistingTags.value.includes(tagText)
}

function toggleImageDetailExistingTag(tagText: string) {
  const normalized = tagText.trim()
  if (!normalized) return
  if (isImageDetailExistingTagSelected(normalized)) {
    imageDetailCustomTagSelectedExistingTags.value = imageDetailCustomTagSelectedExistingTags.value.filter((tag) => tag !== normalized)
    return
  }
  imageDetailCustomTagSelectedExistingTags.value = [...imageDetailCustomTagSelectedExistingTags.value, normalized]
}

async function submitImageDetailCustomTagDraft() {
  const imageId = activeImageDetailId.value
  if (!imageId) return
  const input = imageDetailCustomTagDraft.value.trim()
  const selectedTags = Array.from(
    new Set(imageDetailCustomTagSelectedExistingTags.value.map((tag) => tag.trim()).filter((tag) => tag.length > 0)),
  )
  if (!input && selectedTags.length === 0) return
  try {
    const matched = input ? await findExactKnownAutoTag(input) : null
    if (input && matched) {
      imageDetailCustomTagConflict.value = {
        input,
        tagEn: matched.tagEn,
        tagZh: matched.tagZh ?? null,
      }
      imageDetailCustomTagEditorOpen.value = false
      return
    }
    const existingCustomTagSet = new Set(activeImageCustomTags.value.map((tag) => tag.tagText))
    if (input && !existingCustomTagSet.has(input)) {
      await addImageUserCustomTag(imageId, input)
      existingCustomTagSet.add(input)
    }
    for (const selectedTag of selectedTags) {
      if (existingCustomTagSet.has(selectedTag)) continue
      await addImageUserCustomTag(imageId, selectedTag)
      existingCustomTagSet.add(selectedTag)
    }
    imageDetailCustomTagDraft.value = ''
    imageDetailCustomTagEditorOpen.value = false
    imageDetailCustomTagSelectedExistingTags.value = []
    imageDetailCustomTagExpandedFolderIds.value = []
  } catch (error) {
    errorText.value = formatError(error)
  }
}

async function resolveImageDetailCustomTagConflict(mode: 'supplement' | 'custom') {
  const conflict = imageDetailCustomTagConflict.value
  const imageId = activeImageDetailId.value
  if (!conflict || !imageId) return
  try {
    if (mode === 'supplement') {
      await addImageUserSupplementTag(imageId, conflict.tagEn, conflict.tagZh)
    } else {
      const suffix = '（自定义）'
      const targetTag = conflict.input.endsWith(suffix) ? conflict.input : `${conflict.input}${suffix}`
      await addImageUserCustomTag(imageId, targetTag)
    }
    imageDetailCustomTagConflict.value = null
    imageDetailCustomTagDraft.value = ''
  } catch (error) {
    errorText.value = formatError(error)
  }
}

async function removeImageDetailCustomTag(tagText: string) {
  const imageId = activeImageDetailId.value
  if (!imageId) return
  try {
    await removeImageUserCustomTag(imageId, tagText)
  } catch (error) {
    errorText.value = formatError(error)
  }
}

async function removeImageDetailSupplementTag(tagEn: string) {
  const imageId = activeImageDetailId.value
  if (!imageId) return
  try {
    await removeImageUserSupplementTag(imageId, tagEn)
  } catch (error) {
    errorText.value = formatError(error)
  }
}

async function refreshImageDetailSupplementSuggestionsNow() {
  if (!imageDetailSupplementPickerOpen.value) return
  const keyword = imageDetailSupplementQuery.value.trim()
  if (!keyword) {
    imageDetailSupplementSuggestions.value = []
    imageDetailSupplementSuggestLoading.value = false
    return
  }
  const token = imageDetailSupplementSuggestRequestToken.value + 1
  imageDetailSupplementSuggestRequestToken.value = token
  imageDetailSupplementSuggestLoading.value = true
  try {
    const rows = await suggestKnownAutoTagsForInput(keyword, 60, { includeDictionary: true })
    if (token !== imageDetailSupplementSuggestRequestToken.value) return
    const existing = new Set(activeImageSupplementTags.value.map((item) => item.tagEn))
    imageDetailSupplementSuggestions.value = rows.filter((item) => !existing.has(item.tagEn))
  } catch (error) {
    if (token !== imageDetailSupplementSuggestRequestToken.value) return
    imageDetailSupplementSuggestions.value = []
    errorText.value = formatError(error)
  } finally {
    if (token === imageDetailSupplementSuggestRequestToken.value) {
      imageDetailSupplementSuggestLoading.value = false
    }
  }
}

function queueImageDetailSupplementSuggestions() {
  if (imageDetailSupplementSuggestTimer.value !== null) {
    window.clearTimeout(imageDetailSupplementSuggestTimer.value)
    imageDetailSupplementSuggestTimer.value = null
  }
  imageDetailSupplementSuggestTimer.value = window.setTimeout(() => {
    imageDetailSupplementSuggestTimer.value = null
    void refreshImageDetailSupplementSuggestionsNow()
  }, 140)
}

function openImageDetailSupplementPicker() {
  imageDetailSupplementPickerOpen.value = true
  imageDetailSupplementQuery.value = ''
  imageDetailSupplementSuggestions.value = []
}

function closeImageDetailSupplementPicker() {
  imageDetailSupplementPickerOpen.value = false
  imageDetailSupplementQuery.value = ''
  imageDetailSupplementSuggestions.value = []
  imageDetailSupplementSuggestLoading.value = false
}

async function addImageDetailSupplementTag(suggestion: KnownAutoTagSuggestion) {
  const imageId = activeImageDetailId.value
  if (!imageId) return
  try {
    await addImageUserSupplementTag(imageId, suggestion.tagEn, suggestion.tagZh ?? null)
    closeImageDetailSupplementPicker()
  } catch (error) {
    errorText.value = formatError(error)
  }
}

function searchByTagFromImageDetail(tagEn: string, tagZh?: string | null) {
  searchBySingleTag(tagEn, tagZh ?? null)
  closeImageDetail()
}

function formatFileSize(bytes: number) {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 B'
  const units = ['B', 'KB', 'MB', 'GB']
  let value = bytes
  let unitIndex = 0
  while (value >= 1024 && unitIndex < units.length - 1) {
    value /= 1024
    unitIndex += 1
  }
  return `${value.toFixed(unitIndex === 0 ? 0 : 1)} ${units[unitIndex]}`
}

function formatTime(timestamp: number) {
  if (!Number.isFinite(timestamp) || timestamp <= 0) return '--'
  return new Date(timestamp).toLocaleString('zh-CN')
}

function closeSidebarByToggle() {
  sidebarHoverOpen.value = false
}

function toggleReferenceBoardSidebarsDisabled() {
  referenceBoardSidebarsDisabled.value = !referenceBoardSidebarsDisabled.value
  if (referenceBoardSidebarsDisabled.value) {
    sidebarHoverOpen.value = false
    rightSidebarHoverOpen.value = false
  }
  closeReferenceBoardCanvasMenu()
  saveLastWorkspaceState()
}

function openGallerySlideshow() {
  if (visibleImages.value.length === 0) return
  galleryBrowseModeBeforeSlideshow.value =
    galleryBrowseMode.value === 'carousel' ? 'default' : galleryBrowseMode.value
  const firstRenderedImageId = renderedLayoutItems.value[0]?.id
  const firstRenderedIndex = firstRenderedImageId
    ? visibleImages.value.findIndex((image) => image.id === firstRenderedImageId)
    : -1
  slideshowStartIndex.value = firstRenderedIndex >= 0 ? firstRenderedIndex : 0
  slideshowOpen.value = true
  galleryBrowseMode.value = 'carousel'
  sidebarHoverOpen.value = false
  rightSidebarHoverOpen.value = false
  isLeftSidebarPreheatActive.value = false
  isRightSidebarPreheatActive.value = false
}

function closeGallerySlideshow() {
  slideshowOpen.value = false
  galleryBrowseMode.value = galleryBrowseModeBeforeSlideshow.value
  isLeftSidebarPreheatActive.value = false
  isRightSidebarPreheatActive.value = false
}

function setGalleryBrowseMode(mode: GalleryBrowseMode) {
  if (mode === 'carousel') {
    openGallerySlideshow()
    return
  }
  galleryBrowseMode.value = mode
  if (mode === 'sidebar-disabled') {
    sidebarHoverOpen.value = false
    rightSidebarHoverOpen.value = false
    isLeftSidebarPreheatActive.value = false
    isRightSidebarPreheatActive.value = false
  }
}

function collectMigrationFrontendSettings() {
  const localStorageSnapshot: Record<string, string> = {}
  for (let index = 0; index < localStorage.length; index += 1) {
    const key = localStorage.key(index)
    if (!key || !key.startsWith('illutag.')) continue
    const value = localStorage.getItem(key)
    if (value !== null) {
      localStorageSnapshot[key] = value
    }
  }
  return {
    localStorage: localStorageSnapshot,
  }
}

function applyMigrationFrontendSettings(settings?: MigrationBackupInspection['frontendSettings']) {
  const snapshot = settings?.localStorage
  if (!snapshot || typeof snapshot !== 'object') return
  for (const [key, value] of Object.entries(snapshot)) {
    if (!key.startsWith('illutag.')) continue
    localStorage.setItem(key, String(value))
  }
  initAppSettingsFromStorage()
  initAutoScanOnStartupFromStorage()
  expandedReferenceBoardFolderIds.value = readStoredIdSet(expandedReferenceBoardFolderIdsStorageKey)
  previewReferenceBoardIds.value = readStoredIdSet(previewReferenceBoardIdsStorageKey)
}

async function exportMigrationBackup() {
  const destination = await save({
    title: '导出 illuTag 数据迁移备份',
    defaultPath: `illutag-backup-${new Date().toISOString().slice(0, 10)}.json`,
    filters: [{ name: 'illuTag 数据备份', extensions: ['json'] }],
  })
  if (!destination || Array.isArray(destination)) return
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    await invoke('export_data_migration_backup_command', {
      destinationPath: destination,
      frontendSettings: collectMigrationFrontendSettings(),
    })
    statusText.value = '数据迁移备份已导出'
    errorText.value = ''
  } catch (error) {
    errorText.value = formatError(error)
  }
}

async function importMigrationBackup() {
  const selected = await open({
    title: '导入 illuTag 数据迁移备份',
    multiple: false,
    filters: [{ name: 'illuTag 数据备份', extensions: ['json'] }],
  })
  if (!selected || Array.isArray(selected)) return
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    const inspection = await invoke<MigrationBackupInspection>('inspect_data_migration_backup_command', {
      backupPath: selected,
    })
    const pathMappings: MigrationBackupPathMapping[] = []
    for (const status of inspection.pathStatuses) {
      if (status.exists) continue
      const remapped = await open({
        title: `选择新图库路径：${status.path}`,
        directory: true,
        multiple: false,
      })
      if (!remapped || Array.isArray(remapped)) {
        errorText.value = `已取消导入：缺少路径重映射 ${status.path}`
        return
      }
      pathMappings.push({ from: status.path, to: remapped })
    }
    library.value = await invoke<LibraryStore>('import_data_migration_backup_command', {
      backupPath: selected,
      pathMappings,
    })
    applyMigrationFrontendSettings(inspection.frontendSettings)
    await refreshArtistSettings()
    statusText.value = `已导入备份：${inspection.imageCount} 张图片，${inspection.referenceBoardCount} 个参考板`
    errorText.value = ''
  } catch (error) {
    errorText.value = formatError(error)
  }
}

async function exportOrganizedFolderResult(selection: OrganizedExportSelection = {
  selectedFolderIds: null,
  excludedFolderIds: null,
}) {
  const destination = await open({
    title: '选择整理结果导出目录',
    directory: true,
    multiple: false,
  })
  if (!destination || Array.isArray(destination)) return
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    const manifest = await invoke<OrganizedExportManifest>('export_organized_folder_result_command', {
      destinationDir: destination,
      selectedFolderIds: selection.selectedFolderIds,
      excludedFolderIds: selection.excludedFolderIds,
    })
    statusText.value = `整理结果已导出：${manifest.entries.length} 个文件`
    errorText.value = ''
  } catch (error) {
    errorText.value = formatError(error)
  }
}

function requestFolderImageDropMode(mode: FolderImageDropMode) {
  if (mode === folderImageDropMode.value) return
  if (mode === 'copy') {
    setFolderImageDropMode('copy')
    return
  }
  folderImageMoveConfirmOpen.value = true
  void nextTick(() => folderImageMoveCancelButton.value?.focus())
}

function confirmFolderImageMove() {
  if (!folderImageMoveConfirmOpen.value) return
  setFolderImageDropMode('move')
  folderImageMoveConfirmOpen.value = false
}

const {
  gpuRuntimeStatus, gpuRuntimeError, gpuRuntimeBusy, gpuRuntimeInstalling, gpuRuntimeCancelling,
  refreshGpuRuntimeStatus, startGpuRuntime, cancelGpuRuntime,
} = useGpuRuntime(() => setInferenceDevice('cuda'))

const settingsViewHandlers = {
  closeSettings,
  onArtistSettingsSaved,
  onArtistRecognitionApplied: onArtistAssignmentChanged,
  useCpuInference: () => setInferenceDevice('cpu'),
  detectGpuRuntime: () => startGpuRuntime('probe'),
  chooseGpuPython: () => startGpuRuntime('probe', true),
  installGpuRuntime: () => startGpuRuntime('install'),
  cancelGpuRuntime,
  requestFolderImageDropMode,
  setSidebarPinned,
  setAutoHideTitlebarInWindowMode,
  setThemeMode,
  setAutoFixRightSidebarOnPreview,
  setShowGalleryScrollbar,
  setGalleryScrollbarSidebarMode,
  setThumbnailCacheEnabled,
  exportMigrationBackup,
  importMigrationBackup,
  exportOrganizedFolderResult,
  checkForUpdates,
  openLatestRelease,
  openDataDirectory,
  selectDataDirectory,
  startThumbnailGeneration,
  pauseThumbnailGeneration,
  resumeThumbnailGeneration,
  stopThumbnailGeneration,
  clearThumbnailCache,
  rebuildThumbnailCache,
  startAtmosphereGeneration,
  pauseAtmosphereGeneration,
  resumeAtmosphereGeneration,
  stopAtmosphereGeneration,
  rebuildAtmosphereSignatureCache,
  startColorSignatureGeneration,
  pauseColorSignatureGeneration,
  resumeColorSignatureGeneration,
  stopColorSignatureGeneration,
  rebuildColorSignatureCache,
  setAutoScanOnStartup,
  runOneClickScan,
  startScanAllFolders,
  pauseScanAllFolders,
  resumeScanAllFolders,
  stopScanAllFolders,
  startNaturalLanguageScan,
  pauseNaturalLanguageScan,
  resumeNaturalLanguageScan,
  stopNaturalLanguageScan,
  addFolder,
  pickFolder,
  setFolderPathInput(value: string) {
    folderPathInput.value = value
  },
  removeFolder: openRemoveFolderConfirm,
  onSettingsScroll,
  retryProcessingFailure,
  copyProcessingFailurePath,
  revealProcessingFailurePath,
}

const leftSidebarHandlers = {
  closeHover: closeSidebarByHover,
  closeByToggle: closeSidebarByToggle,
  showAllImages: () => { closeSettings(); leaveArtistGallery(); showAllImages() },
  showRandomImages: () => { closeSettings(); leaveArtistGallery(); showRandomImages() },
  showFavoriteImages: () => { closeSettings(); leaveArtistGallery(); showFavoriteImages() },
  showUnclassifiedImages: () => { closeSettings(); leaveArtistGallery(); showUnclassifiedImages() },
  showTrashImages: () => { closeSettings(); leaveArtistGallery(); showTrashImages() },
  showArtistsDirectory: () => showArtistsDirectory(),
  showFavoriteArtistsGallery,
  openTagManager: () => { closeSettings(); openTagManagerPanel() },
  openFolderSectionMenu,
  openFolderMenu,
  startFolderPointer,
  onUserFolderRowClick: (folder: Parameters<typeof onUserFolderRowClick>[0]) => {
    closeSettings()
    leaveArtistGallery()
    onUserFolderRowClick(folder)
  },
  startUserFolderRename,
  toggleFolderExpanded,
  setRenamingUserFolderName,
  onUserFolderRenameEnter,
  cancelUserFolderRename,
  commitUserFolderRename,
  startComposingUserFolderRename,
  endComposingUserFolderRename,
  openSettings,
  openCreateFolderDraft,
  canEditFolderRule,
  openFolderRuleEditor,
  deleteUserFolder,
  commitFolderDraft,
  setNewFolderName,
  closeCreateFolderDraft,
  setComposingFolderName,
}

const rightSidebarHandlers = {
  closeHover: closeRightSidebarByHover,
  setRightSidebarPinned,
  toggleReferenceBoardPreview,
  removeReferenceBoardPreview,
  startPreviewBoardItemPointerDrag,
  startPreviewBoardItemDrag,
  onPreviewBoardItemDragOverPreview,
  onPreviewBoardItemDragOverBoard,
  dropPreviewBoardItem,
  endPreviewBoardItemDrag,
  startReferenceBoardFolderDrag,
  startReferenceBoardDrag,
  onReferenceBoardDragOverFolder,
  onReferenceBoardDragOverBoard,
  onReferenceBoardDragOverSpace,
  dropOnReferenceBoardFolder,
  dropOnReferenceBoard,
  dropOnReferenceBoardSpace,
  endReferenceBoardDrag,
  openBoardSpaceMenu,
  openReferenceBoardFolderMenu,
  onReferenceBoardFolderRowClick,
  toggleReferenceBoardFolderExpanded,
  showReferenceBoard,
  onPreviewReferenceThumbClick,
  openReferenceBoardMenu,
  openBoardDraft,
  startReferenceBoardFolderRename,
  setRenamingReferenceBoardFolderName,
  onReferenceBoardFolderRenameEnter,
  cancelReferenceBoardFolderRename,
  commitReferenceBoardFolderRename,
  startComposingReferenceBoardFolderRename,
  endComposingReferenceBoardFolderRename,
  renameReferenceBoardFolder: startReferenceBoardFolderRename,
  deleteReferenceBoardFolder,
  startReferenceBoardRename,
  setRenamingReferenceBoardName,
  onReferenceBoardRenameEnter,
  cancelReferenceBoardRename,
  commitReferenceBoardRename,
  startComposingReferenceBoardRename,
  endComposingReferenceBoardRename,
  renameReferenceBoard: startReferenceBoardRename,
  deleteReferenceBoard,
  commitBoardDraft,
  closeBoardDraft,
  setNewBoardName,
  setComposingBoardName,
}

const referenceBoardViewHandlers = {
  zoomReferenceBoard,
  startBoardPan,
  startBoardItemMove,
  startBoardItemResize,
  startBoardItemRotate,
  onReferenceBoardExternalImageDragOver,
  onReferenceBoardExternalImageDrop,
  removeReferenceBoardItem,
  openReferenceBoardItemMenu,
  openReferenceBoardCanvasMenu,
  convertFileSrc,
}

const galleryViewHandlers = {
  leaveArtistGallery,
  returnToArtistsDirectory,
  toggleActiveArtistFavorite: () => {
    if (activeArtist.value) void toggleArtistFavorite(activeArtist.value)
  },
  selectFavoriteArtistFromFeed: (account: ArtistAccount) => showArtistGallery(account, 'favorite_artists'),
  setGalleryElement,
  onGalleryScroll,
  setSearchViewportState,
  triggerSearchRevealByHotspot,
  onGalleryWheel,
  onGalleryPreviewBoardItemDragOver,
  onGalleryPreviewBoardItemDrop,
  endPreviewBoardItemDrag,
  setSearchPointerInside,
  setSearchFocus,
  hideSearchPanel,
  setSearchZhInput,
  openSearchZhSuggestionPanel,
  closeSearchZhSuggestionPanelDeferred,
  selectSearchZhSuggestion,
  removeSearchZhSuggestion,
  setSearchEnQuery,
  setSearchFileNameQuery,
  setSearchNaturalLanguageQuery,
  setSearchMode,
  setExternalImageSearchType,
  setSearchConfidenceMin,
  setSearchConfidenceMax,
  executeGallerySearch,
  clearExternalImageSearch,
  clearAllSearchInputs,
  setExternalImageQueryUrl,
  pasteExternalImageSearchFromPasteEvent,
  setExternalImageSearchFromFile,
  selectExternalImageSearchFile,
  pasteExternalImageSearchFromClipboard,
  openSettings,
  toggleActiveFolderUnclassifiedOnly,
  scrollGalleryToCurrentTop,
  startImagePress,
  clearImagePress,
  toggleGalleryImageFavorite,
  openGalleryImageDetail: openGalleryImageDetailFromGallery,
  openGalleryImageMenu,
  openGalleryImageWithDefaultApp,
  revealGalleryImageInFileManager,
  copyGalleryImageToClipboard,
  exitGalleryBatchMode,
  toggleSelectAllGalleryBatchImages,
  onGalleryBatchAction,
  toggleGalleryBatchImageSelection,
  appendGalleryBatchImageSelection,
  setGalleryBrowseMode,
  loadMoreGalleryImages,
}

const overlayHandlers = {
  toggleReferenceBoardSidebarsDisabled,
  copyReferenceBoardItemToClipboard,
  canImportReferenceBoardItemToLibrary,
  importSelectedReferenceItemToLibrary,
  exportReferenceBoardItem,
  flipReferenceBoardItemHorizontal,
  flipReferenceBoardItemVertical,
  removeReferenceBoardItem,
  pasteReferenceBoardContent,
  autoArrangeActiveReferenceBoard,
}

function readStoredIdSet(key: string) {
  const raw = localStorage.getItem(key)
  if (!raw) return new Set<number>()
  try {
    const parsed = JSON.parse(raw)
    if (!Array.isArray(parsed)) return new Set<number>()
    return new Set(
      parsed
        .map((value) => Number(value))
        .filter((value) => Number.isFinite(value) && value > 0),
    )
  } catch {
    return new Set<number>()
  }
}

function readStoredWorkspaceState(): LastWorkspaceState | null {
  const raw = localStorage.getItem(lastWorkspaceStateStorageKey)
  if (!raw) return null
  try {
    const parsed = JSON.parse(raw) as Partial<LastWorkspaceState>
    const parsedViewMode = parsed.viewMode
    if (parsedViewMode !== 'gallery' && parsedViewMode !== 'settings' && parsedViewMode !== 'board') {
      return null
    }
    const parsedBoardId =
      typeof parsed.activeReferenceBoardId === 'number' && Number.isFinite(parsed.activeReferenceBoardId)
        ? parsed.activeReferenceBoardId
        : null
    return {
      viewMode: parsedViewMode,
      activeReferenceBoardId: parsedBoardId,
    }
  } catch {
    return null
  }
}

function createDefaultReferenceBoardViewState(): ReferenceBoardViewState {
  return { scale: 1, pan: { x: 80, y: 72 }, selectedItemId: null }
}

function createEmptyReferenceBoardMemoryState(): ReferenceBoardMemoryState {
  return { version: 2, activeReferenceBoardId: null, boards: {}, referenceBoardSidebarsDisabled: false }
}

function normalizeReferenceBoardViewState(parsed: Partial<ReferenceBoardViewState> | null | undefined): ReferenceBoardViewState {
  const fallback = createDefaultReferenceBoardViewState()
  const parsedPan = parsed?.pan
  return {
    scale: typeof parsed?.scale === 'number' && Number.isFinite(parsed.scale)
      ? clamp(parsed.scale, 0.1, 20)
      : fallback.scale,
    pan: parsedPan && typeof parsedPan.x === 'number' && Number.isFinite(parsedPan.x) && typeof parsedPan.y === 'number' && Number.isFinite(parsedPan.y)
      ? { x: parsedPan.x, y: parsedPan.y }
      : fallback.pan,
    selectedItemId: typeof parsed?.selectedItemId === 'number' && Number.isFinite(parsed.selectedItemId)
      ? parsed.selectedItemId
      : null,
  }
}

function normalizeReferenceBoardMemoryState(
  parsed: Partial<ReferenceBoardMemoryState> & LegacyReferenceBoardMemoryState,
): ReferenceBoardMemoryState | null {
  const parsedBoardId =
    typeof parsed.activeReferenceBoardId === 'number' && Number.isFinite(parsed.activeReferenceBoardId)
      ? parsed.activeReferenceBoardId
      : null
  const boards: Record<string, ReferenceBoardViewState> = {}
  if (parsed.boards && typeof parsed.boards === 'object') {
    for (const [boardId, value] of Object.entries(parsed.boards)) {
      const numericBoardId = Number(boardId)
      if (!Number.isFinite(numericBoardId) || numericBoardId <= 0) continue
      boards[String(numericBoardId)] = normalizeReferenceBoardViewState(value)
    }
  }
  if (parsedBoardId !== null && !boards[String(parsedBoardId)]) {
    boards[String(parsedBoardId)] = normalizeReferenceBoardViewState({
      scale: parsed.referenceBoardScale,
      pan: parsed.referenceBoardPan,
      selectedItemId: parsed.selectedReferenceBoardItemId,
    })
  }
  return { version: 2, activeReferenceBoardId: parsedBoardId, boards, referenceBoardSidebarsDisabled: Boolean(parsed.referenceBoardSidebarsDisabled) }
}

function readStoredReferenceBoardMemoryState(
  fallbackWorkspaceState?: (LastWorkspaceState & LegacyReferenceBoardMemoryState) | null,
): ReferenceBoardMemoryState | null {
  const raw = localStorage.getItem(referenceBoardMemoryStateStorageKey)
  if (raw) {
    try {
      return normalizeReferenceBoardMemoryState(JSON.parse(raw) as Partial<ReferenceBoardMemoryState> & LegacyReferenceBoardMemoryState)
    } catch {}
  }

  if (fallbackWorkspaceState?.viewMode === 'board' && fallbackWorkspaceState.activeReferenceBoardId !== null) {
    return normalizeReferenceBoardMemoryState(fallbackWorkspaceState)
  }

  return null
}

function saveBoardViewState(boardId: number | null, immediate = false) {
  if (boardId === null) return
  referenceBoardMemoryState.value = {
    ...referenceBoardMemoryState.value,
    version: 2,
    boards: {
      ...referenceBoardMemoryState.value.boards,
      [String(boardId)]: normalizeReferenceBoardViewState({
        scale: boardScale.value,
        pan: { ...boardPan.value },
        selectedItemId: selectedReferenceBoardItemId.value,
      }),
    },
  }
  if (referenceBoardMemoryPersistTimer.value !== null) {
    window.clearTimeout(referenceBoardMemoryPersistTimer.value)
    referenceBoardMemoryPersistTimer.value = null
  }
  const persist = () => localStorage.setItem(referenceBoardMemoryStateStorageKey, JSON.stringify(referenceBoardMemoryState.value))
  if (immediate) persist()
  else {
    referenceBoardMemoryPersistTimer.value = window.setTimeout(() => {
      referenceBoardMemoryPersistTimer.value = null
      persist()
    }, 150)
  }
}

function setLastActiveBoardId(boardId: number | null, immediate = false) {
  if (boardId === null) return
  referenceBoardMemoryState.value = {
    ...referenceBoardMemoryState.value,
    version: 2,
    activeReferenceBoardId: boardId,
    referenceBoardSidebarsDisabled: referenceBoardSidebarsDisabled.value,
  }
  if (referenceBoardMemoryPersistTimer.value !== null) {
    window.clearTimeout(referenceBoardMemoryPersistTimer.value)
    referenceBoardMemoryPersistTimer.value = null
  }
  const persist = () => localStorage.setItem(referenceBoardMemoryStateStorageKey, JSON.stringify(referenceBoardMemoryState.value))
  if (immediate) persist()
  else {
    referenceBoardMemoryPersistTimer.value = window.setTimeout(() => {
      referenceBoardMemoryPersistTimer.value = null
      persist()
    }, 150)
  }
}

function restoreReferenceBoardMemoryStateFor(boardId: number) {
  const state = referenceBoardMemoryState.value.boards[String(boardId)] ?? createDefaultReferenceBoardViewState()
  boardScale.value = clamp(state.scale, 0.1, 20)
  boardPan.value = { ...state.pan }
  lastBoardPointerWorld.value = null
  const selectedItemId = state.selectedItemId
  const selectedItemExists =
    typeof selectedItemId === 'number' &&
    library.value.referenceBoardItems.some((item) => item.id === selectedItemId && item.boardId === boardId)
  selectedReferenceBoardItemId.value = selectedItemExists ? selectedItemId : null
  if (referenceBoardSidebarsDisabled.value) {
    sidebarHoverOpen.value = false
    rightSidebarHoverOpen.value = false
  }
}

function clearPendingReferenceBoardMemoryRestoreIfApplied(boardId: number) {
  if (pendingReferenceBoardMemoryRestore.value?.activeReferenceBoardId === boardId) {
    pendingReferenceBoardMemoryRestore.value = null
  }
}

function readLegacyReferenceBoardMemoryState(): ReferenceBoardMemoryState | null {
  const raw = localStorage.getItem(lastWorkspaceStateStorageKey)
  if (!raw) return null
  try {
    const parsed = JSON.parse(raw) as Partial<LastWorkspaceState & LegacyReferenceBoardMemoryState>
    if (parsed.viewMode !== 'board' || parsed.activeReferenceBoardId === null) return null
    return normalizeReferenceBoardMemoryState(parsed)
  } catch {
    return null
  }
}

function saveLastWorkspaceState() {
  const state: LastWorkspaceState = {
    viewMode: viewMode.value,
    activeReferenceBoardId:
      viewMode.value === 'board'
        ? activeReferenceBoardId.value
        : pendingReferenceBoardMemoryRestore.value?.activeReferenceBoardId ??
          referenceBoardMemoryState.value.activeReferenceBoardId ??
          null,
  }

  localStorage.setItem(lastWorkspaceStateStorageKey, JSON.stringify(state))
}

function restorePendingWorkspaceState() {
  if (workspaceRestoreApplied.value) return
  const state = pendingWorkspaceRestore.value
  if (!state) return
  workspaceRestoreApplied.value = true
  pendingWorkspaceRestore.value = null

  if (state.viewMode !== 'board' || state.activeReferenceBoardId === null) return
  const boardExists = library.value.referenceBoards.some((board) => board.id === state.activeReferenceBoardId)
  if (!boardExists) {
    viewMode.value = 'gallery'
    activeReferenceBoardId.value = null
    saveLastWorkspaceState()
    return
  }

  syncReferenceBoardMemoryStateWithLibrary()
  showReferenceBoard(state.activeReferenceBoardId, true)
  clearPendingReferenceBoardMemoryRestoreIfApplied(state.activeReferenceBoardId)
}

function syncReferenceBoardMemoryStateWithLibrary() {
  const validBoardIds = new Set(library.value.referenceBoards.map((board) => board.id))
  const nextBoards = Object.fromEntries(
    Object.entries(referenceBoardMemoryState.value.boards)
      .filter(([boardId]) => validBoardIds.has(Number(boardId)))
      .map(([boardId, state]) => {
        const selectedItemId = state.selectedItemId
        const selectedItemExists =
          selectedItemId !== null &&
          library.value.referenceBoardItems.some((item) => item.id === selectedItemId && item.boardId === Number(boardId))
        return [boardId, { ...state, selectedItemId: selectedItemExists ? selectedItemId : null }]
      }),
  )
  referenceBoardMemoryState.value = { ...referenceBoardMemoryState.value, boards: nextBoards }
}

function clamp(value: number, min: number, max: number) {
  return Math.min(max, Math.max(min, value))
}

function galleryScrollScopeKeyOf(folderId: number | 'all' | 'random' | 'favorites' | 'unclassified' | 'trash') {
  if (folderId === 'all') return 'all'
  if (folderId === 'random') return 'random'
  if (folderId === 'favorites') return 'favorites'
  if (folderId === 'unclassified') return 'unclassified'
  if (folderId === 'trash') return 'trash'
  return `folder:${folderId}`
}

function scrollGalleryToCurrentTop() {
  scrollGalleryToTop(galleryScrollScopeKeyOf(activeUserFolderId.value))
}

function isPointInsideExternalImageSearchDropZone(x: number, y: number) {
  const node = document.elementFromPoint(x, y) as HTMLElement | null
  if (!node) return false
  return Boolean(node.closest('.gallery-search__lens-drop'))
}

async function setExternalImageSearchFromGalleryDrag(imageId: string) {
  return setExternalImageSearchFromGalleryImage(imageId)
}

function formatError(error: unknown) {
  return error instanceof Error ? error.message : String(error)
}

console.info(
  `[startup-prof] App.vue setup_end_ms=${performance.now().toFixed(1)} duration_ms=${(performance.now() - appSetupStartMs).toFixed(1)}`,
)
</script>

<template>
  <div
    class="app-shell"
    :class="{
      'is-sidebar-pinned': sidebarPinnedEffective,
      'is-gallery-view': viewMode === 'gallery',
      'is-settings-view': isSettingsView,
      'is-left-sidebar-preheat-active': isLeftSidebarPreheatActive && !sidebarOpen,
      'is-right-sidebar-preheat-active': isRightSidebarPreheatActive && !rightSidebarOpen,
      'is-titlebar-pinned': isTitlebarPinned,
      'is-window-maximized': isWindowMaximized,
      'is-gallery-search-active': isSearchFocused || isSearchPointerInside,
      'is-reference-board-sidebars-disabled': viewMode === 'board' && referenceBoardSidebarsDisabled,
      'is-gallery-sidebars-disabled': gallerySidebarsDisabled,
      'is-gallery-scrollbar-active': galleryScrollbarActive,
      'is-gallery-scrollbar-sidebar-hidden': galleryScrollbarHidesRightSidebar,
      'is-gallery-scrollbar-sidebar-fixed': galleryScrollbarFixesRightSidebar,
      'theme-light': themeMode === 'light',
      'theme-dark': themeMode === 'dark',
    }"
  >
    <div class="app-titlebar-hotspot" @mouseenter="showTitlebarByHotspot" />
    <header
      v-if="isTitlebarPinned"
      class="app-titlebar"
      @mouseenter="onTitlebarMouseEnter"
      @mouseleave="onTitlebarMouseLeave"
      @pointerdown="onTitlebarPointerDown"
      @dblclick="onTitlebarDoubleClick"
    >
      <div class="app-titlebar__left">
        <span class="app-titlebar__brand">illuTag</span>
        <span class="app-titlebar__view">
          {{ viewMode === 'board' ? '参考板' : viewMode === 'artists' ? '画师' : '图库' }}
        </span>
      </div>
      <div
        class="app-titlebar__drag"
      />
      <div class="app-titlebar__right">
        <button
          v-if="updateAvailable"
          class="app-titlebar__button app-titlebar__button--win app-titlebar__button--update"
          type="button"
          :aria-label="`发现新版本 ${updateLatestVersion}`"
          :title="`发现新版本 ${updateLatestVersion}，打开 GitHub Releases`"
          @click="openLatestRelease"
        >
          <UpdateRotation
            class="app-titlebar__button--update-icon"
            theme="outline"
            :size="15"
            :fill="['currentColor']"
            aria-hidden="true"
          />
        </button>
        <button
          class="app-titlebar__button app-titlebar__button--win app-titlebar__button--pin"
          :class="{ 'is-active': isWindowAlwaysOnTop }"
          type="button"
          :aria-label="isWindowAlwaysOnTop ? '取消置顶' : '窗口置顶'"
          @click="toggleWindowAlwaysOnTop"
        >
          <Pushpin
            class="app-titlebar__button--pin-icon"
            theme="outline"
            :size="14"
            :fill="['currentColor']"
            aria-hidden="true"
          />
        </button>
        <button
          class="app-titlebar__button app-titlebar__button--win app-titlebar__button--minimize"
          type="button"
          aria-label="最小化"
          @click="minimizeWindow"
        >
          <span class="app-titlebar__button-icon" aria-hidden="true" />
        </button>
        <button
          class="app-titlebar__button app-titlebar__button--win"
          :class="isWindowMaximized ? 'app-titlebar__button--restore' : 'app-titlebar__button--maximize'"
          type="button"
          :aria-label="isWindowMaximized ? '还原' : '最大化'"
          @click="toggleWindowMaximize"
        >
          <span class="app-titlebar__button-icon" aria-hidden="true" />
        </button>
        <button
          class="app-titlebar__button app-titlebar__button--win app-titlebar__button--close"
          type="button"
          aria-label="关闭"
          @click="closeWindow"
        >
          <span class="app-titlebar__button-icon" aria-hidden="true" />
        </button>
      </div>
    </header>
    <div v-if="!isSettingsView" class="sidebar-hotspot" @mouseenter="openSidebarByHover">
      <MoreApp class="sidebar-hotspot__icon" theme="outline" :size="15" :fill="['currentColor']" aria-hidden="true" />
    </div>
    <div class="right-sidebar-hotspot" @mouseenter="openRightSidebarByHover">
      <MoreApp class="sidebar-hotspot__icon" theme="outline" :size="15" :fill="['currentColor']" aria-hidden="true" />
    </div>

    <LeftSidebar
      :visible="sidebarOpen"
      :sidebar-pinned="sidebarPinnedEffective"
      :view-mode="viewMode"
      :settings-open="settingsOpen"
      :active-user-folder-id="isArtistFilteredGallery ? null : activeUserFolderId"
      :active-artist-id="activeArtist?.id ?? null"
      :artist-return-target="artistGalleryReturnTarget"
      :favorite-artists-gallery-active="favoriteArtistsGalleryActive"
      :artist-directory-count="artistDirectory.length"
      :favorite-artist-count="favoritedArtistDirectoryItems.length"
      :tag-manager-open="tagManagerOpen"
      :folder-tree="folderTree"
      :image-drag-active="Boolean(dragState)"
      :folder-drag-over-id="folderDragOverId"
      :dragged-folder-id="draggedFolderId"
      :renaming-user-folder-id="renamingUserFolderId"
      :renaming-user-folder-name="renamingUserFolderName"
      :folder-context-menu="folderContextMenu"
      :context-menu-style="contextMenuStyle"
      :folder-draft="folderDraft"
      :folder-draft-style="folderDraftStyle"
      :new-folder-name="newFolderName"
      :handlers="leftSidebarHandlers"
    />

    <RightSidebar
      :visible="rightSidebarOpen"
      :right-sidebar-pinned="rightSidebarLayoutFixed"
      :reference-board-rows="referenceBoardRows"
      :active-reference-board-id="activeReferenceBoardId"
      :preview-board-item-drag="previewBoardItemDrag"
      :gallery-image-drag-state="dragState ? { overBoardId: dragState.overBoardId } : null"
      :preview-reference-board-ids="[...previewReferenceBoardIds]"
      :reference-board-preview-blocks="referenceBoardPreviewBlocks"
      :dragged-reference-board-id="draggedReferenceBoardId"
      :dragged-reference-board-folder-id="draggedReferenceBoardFolderId"
      :reference-board-drag-over-kind="referenceBoardDragOverKind"
      :reference-board-drag-over-id="referenceBoardDragOverId"
      :board-context-menu="boardContextMenu"
      :board-context-menu-style="boardContextMenuStyle"
      :board-draft="boardDraft"
      :board-draft-style="boardDraftStyle"
      :new-board-name="newBoardName"
      :renaming-reference-board-folder-id="renamingReferenceBoardFolderId"
      :renaming-reference-board-folder-name="renamingReferenceBoardFolderName"
      :renaming-reference-board-id="renamingReferenceBoardId"
      :renaming-reference-board-name="renamingReferenceBoardName"
      :handlers="rightSidebarHandlers"
    />

    <main
      class="workspace"
      :class="{
        'is-titlebar-pinned': isTitlebarPinned,
        'is-reference-preview-active': isReferencePreviewActive && rightSidebarLayoutFixed,
        'is-right-sidebar-fixed': rightSidebarLayoutFixed,
      }"
    >
      <Transition name="workspace-switch" mode="out-in">
        <div :key="workspaceTransitionKey" class="workspace-view">
          <ReferenceBoardView
            v-if="viewMode === 'board'"
            :active-reference-board="activeReferenceBoard"
            :active-reference-board-items="activeReferenceBoardItems"
            :board-pan="boardPan"
            :board-scale="boardScale"
            :board-canvas-bounds="activeBoardCanvasBounds"
            :selected-reference-board-item-id="selectedReferenceBoardItemId"
            :handlers="referenceBoardViewHandlers"
          />

          <ArtistsView
            v-else-if="viewMode === 'artists'"
            :items="artistDirectory"
            :loading="artistDirectoryLoading"
            :recognition-enabled="Boolean(artistConfig?.enabled)"
            :initial-tab="artistsViewInitialTab"
            :initial-search-query="artistsDirectorySearchQuery"
            :initial-sort="artistsDirectorySort"
            :saved-scroll-top="artistsDirectoryScrollTop"
            @select-artist="showArtistGallery($event, 'directory')"
            @toggle-favorite="toggleArtistFavorite"
            @open-favorite-artists-feed="showFavoriteArtistsGallery"
            @open-artist-settings="openSettings()"
            @set-scroll-element="onArtistsScrollElementChange"
            @scroll-metrics-change="galleryScrollbarMetricsVersion += 1"
            @update-scroll-top="artistsDirectoryScrollTop = $event"
            @update-search-query="artistsDirectorySearchQuery = $event"
            @update-sort="artistsDirectorySort = $event"
            @update-tab="artistsViewInitialTab = $event"
          />

          <GalleryView
            v-else
            :preview-drag-over-delete-zone="previewDragOverDeleteZone"
            :visible-images="visibleImages"
            :search-panel-style="searchPanelStyle"
            :search-reveal-mode="searchRevealMode"
            :is-search-focused="isSearchFocused"
            :search-zh-input="searchZhInput"
            :search-zh-selected="searchZhSelected"
            :search-zh-suggestions="searchZhSuggestions"
            :search-zh-open="searchZhOpen"
            :search-en-query="searchEnQuery"
            :search-file-name-query="searchFileNameQuery"
            :search-natural-language-query="searchNaturalLanguageQuery"
            :search-mode="searchMode"
            :external-image-search-type="externalImageSearchType"
            :external-image-query-url="externalImageQueryUrl"
            :external-image-query-preview-url="externalImageQueryPreviewUrl"
            :external-image-query-label="externalImageQueryLabel"
            :search-confidence-min="searchConfidenceMin"
            :search-confidence-max="searchConfidenceMax"
            :search-running="searchRunning"
            :search-error="searchError"
            :external-image-device-notice="externalImageDeviceNotice"
            :gallery-browse-mode="galleryBrowseMode"
            :is-loading="isLoading"
            :large-library-mode="galleryUsesPages"
            :artist-scope-name="activeArtist ? artistName(activeArtist) : ''"
            :artist-return-label="artistReturnLabel"
            :artist-scope-favorite="Boolean(activeArtist?.isFavorite)"
            :favorite-artists-mode="favoriteArtistsGalleryActive && !activeArtist"
            :favorite-artist-items="favoritedArtistDirectoryItems"
            :gallery-loaded-image-count="galleryLoadedImageCount"
            :gallery-total-image-count="galleryTotalImageCount"
            :can-load-more-gallery-images="canLoadMoreGalleryImages"
            :is-gallery-page-loading="isGalleryPageLoading"
            :show-unclassified-toggle="showGalleryUnclassifiedToggle"
            :is-unclassified-only="isGalleryUnclassifiedOnly"
            :favorite-image-ids="favoriteVisibleImageIds"
            :is-batch-mode="isGalleryBatchMode"
            :is-batch-all-selected="isGalleryBatchAllSelected"
            :batch-selected-image-ids="galleryBatchSelectedImageIds"
            :batch-action-labels="galleryBatchActionLabels"
            :layout-items="renderedLayoutItems"
            :total-height="totalHeight"
            :content-width="masonryContentWidth"
            :drag-state="dragState ? { imageId: dragState.imageId, x: dragState.x, y: dragState.y } : null"
            :handlers="galleryViewHandlers"
          />
        </div>
      </Transition>
      <div
        v-if="showWorkspaceScrollProgress && !galleryScrollbarActive"
        class="gallery-scroll-progress-indicator"
        aria-hidden="true"
      >
        <div class="gallery-scroll-progress-indicator__track">
          <div
            class="gallery-scroll-progress-indicator__fill"
            :style="{ transform: `scaleY(${workspaceScrollProgress})` }"
          />
        </div>
      </div>
      <div
        v-if="galleryScrollbarActive && galleryScrollableHeight > 1"
        class="gallery-scrollbar"
        @pointerdown="startGalleryScrollbarDrag"
        @pointermove="moveGalleryScrollbarDrag"
        @pointerup="finishGalleryScrollbarDrag"
        @pointercancel="finishGalleryScrollbarDrag"
      >
        <div class="gallery-scrollbar__track">
          <div
            class="gallery-scrollbar__thumb"
            :style="galleryScrollbarThumbStyle"
            @pointerdown.stop="startGalleryScrollbarDrag"
          />
        </div>
      </div>
    </main>

    <AppOverlayLayer
      :reference-board-canvas-menu="referenceBoardCanvasMenu"
      :reference-board-canvas-menu-style="referenceBoardCanvasMenuStyle"
      :reference-board-sidebars-disabled="referenceBoardSidebarsDisabled"
      :is-copying="isCopying"
      :drag-state="dragState"
      :handlers="overlayHandlers"
    />

    <SlideshowOverlay
      v-if="slideshowOpen"
      :images="visibleImages"
      :initial-index="slideshowStartIndex"
      :to-file-src="convertFileSrc"
      @close="closeGallerySlideshow"
      @favorite-toggle="toggleGalleryImageFavorite"
    />

    <div
      v-if="importLibraryFolderPickerItemId !== null"
      class="import-library-picker-layer"
      @click="closeImportLibraryFolderPicker(null)"
    >
      <article class="import-library-picker" @click.stop>
        <h3>加入图库</h3>
        <p>选择要保存到的本地图库文件夹</p>
        <div class="import-library-picker__list">
          <button
            v-for="folder in library.folders"
            :key="folder.id"
            type="button"
            class="import-library-picker__option"
            @click="closeImportLibraryFolderPicker(folder.id)"
          >
            {{ formatDisplayPath(folder.path) }}
          </button>
        </div>
        <div class="import-library-picker__actions">
          <button type="button" class="secondary-button" @click="closeImportLibraryFolderPicker(null)">取消</button>
        </div>
      </article>
    </div>

    <SettingsView
      v-if="settingsOpen"
      :artist-config="artistConfig"
      :sidebar-pinned="sidebarPinned"
      :auto-hide-titlebar-in-window-mode="autoHideTitlebarInWindowMode"
      :auto-fix-right-sidebar-on-preview="autoFixRightSidebarOnPreview"
      :show-gallery-scrollbar="showGalleryScrollbar"
      :gallery-scrollbar-sidebar-mode="galleryScrollbarSidebarMode"
      :folder-image-drop-mode="folderImageDropMode"
      :inference-device="inferenceDevice"
      :gpu-runtime-status="gpuRuntimeStatus"
      :gpu-runtime-error="gpuRuntimeError"
      :gpu-runtime-busy="gpuRuntimeBusy"
      :gpu-runtime-installing="gpuRuntimeInstalling"
      :gpu-runtime-cancelling="gpuRuntimeCancelling"
      :wd-requested-device="lastBackgroundScanProgress?.wdRequestedDevice"
      :wd-actual-device="lastBackgroundScanProgress?.wdActualDevice"
      :wd-fallback-reason="lastBackgroundScanProgress?.wdFallbackReason"
      :clip-image-device-status="clipImageDeviceStatus"
      :thumbnail-cache-enabled="thumbnailCacheEnabled"
      :is-thumbnail-generation-running="isThumbnailGenerationRunning"
      :is-thumbnail-generation-paused="isThumbnailGenerationPaused"
      :thumbnail-progress-text="thumbnailProgressText"
      :thumbnail-progress-percent="thumbnailProgressPercent"
      :thumbnail-recent-errors="thumbnailRecentErrors"
      :is-atmosphere-generation-running="isAtmosphereGenerationRunning"
      :is-atmosphere-generation-paused="isAtmosphereGenerationPaused"
      :atmosphere-progress-text="atmosphereProgressText"
      :atmosphere-progress-percent="atmosphereProgressPercent"
      :atmosphere-recent-errors="atmosphereRecentErrors"
      :is-color-signature-generation-running="isColorSignatureGenerationRunning"
      :is-color-signature-generation-paused="isColorSignatureGenerationPaused"
      :color-signature-progress-text="colorSignatureProgressText"
      :color-signature-progress-percent="colorSignatureProgressPercent"
      :color-signature-recent-errors="colorSignatureRecentErrors"
      :auto-scan-on-startup="autoScanOnStartup"
      :is-one-click-scan-running="startupAutoScanPipelineRunning"
      :is-background-scan-running="isBackgroundScanRunning"
      :is-background-scan-paused="isBackgroundScanPaused"
      :scan-progress-text="scanProgressText"
      :scan-recent-errors="scanRecentErrors"
      :is-natural-language-scan-running="isNaturalLanguageScanRunning"
      :is-natural-language-scan-paused="isNaturalLanguageScanPaused"
      :natural-language-scan-progress-text="naturalLanguageScanProgressText"
      :natural-language-scan-recent-errors="naturalLanguageScanRecentErrors"
      :theme-mode="themeMode"
      :app-version="currentAppVersion"
      :update-checking="updateChecking"
      :update-available="updateAvailable"
      :update-latest-version="updateLatestVersion"
      :update-status-text="updateDisplayText"
      :data-directory-path="dataDirectoryInfo?.dataDir ?? ''"
      :data-directory-warning="dataDirectoryInfo?.fallbackMessage ?? ''"
      :legacy-data-directory-path="dataDirectoryInfo?.legacyDataDir ?? ''"
      :is-selecting-data-directory="isSelectingDataDirectory"
      :next-data-directory-path="nextDataDirectoryPath"
      :data-directory-selection-notice="dataDirectorySelectionNotice"
      :data-directory-selection-error="dataDirectorySelectionError"
      :folder-path-input="folderPathInput"
      :is-picking-folder="isPickingFolder"
      :is-adding-folder="isAddingFolder"
      :is-loading="isLoading"
      :error-text="errorText"
      :folders="library.folders"
      :user-folders="library.userFolders"
      :processing-failures="processingFailures"
      :handlers="settingsViewHandlers"
    />

    <div
      v-if="settingsOpen && folderImageMoveConfirmOpen"
      class="image-detail-modal__dialog-layer image-detail-modal__dialog-layer--top"
      @click.self="folderImageMoveConfirmOpen = false"
    >
      <article
        class="image-detail-modal__dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="folder-image-move-title"
        aria-describedby="folder-image-move-description"
      >
        <h4 id="folder-image-move-title">启用拖动移动？</h4>
        <p id="folder-image-move-description" class="image-detail-modal__dialog-text">
          将图片拖到另一个文件夹时，图片会从当前文件夹移除。其他分类和磁盘上的原图会保留。
        </p>
        <div class="image-detail-modal__dialog-actions">
          <button
            ref="folderImageMoveCancelButton"
            type="button"
            class="secondary-button"
            @click="folderImageMoveConfirmOpen = false"
          >
            继续使用复制
          </button>
          <button type="button" class="primary-button" @click="confirmFolderImageMove()">启用移动</button>
        </div>
      </article>
    </div>

    <div
      v-if="removeFolderConfirmPath"
      class="image-detail-modal__dialog-layer image-detail-modal__dialog-layer--top"
      @click="closeRemoveFolderConfirm()"
    >
      <article class="image-detail-modal__dialog" @click.stop>
        <h4>确认移除索引</h4>
        <p class="image-detail-modal__dialog-text">该操作不会删除本地文件，仅移除该图库文件夹的索引。</p>
        <p class="image-detail-modal__dialog-text">{{ formatDisplayPath(removeFolderConfirmPath) }}</p>
        <div class="image-detail-modal__dialog-actions">
          <button type="button" class="secondary-button" @click="closeRemoveFolderConfirm()">取消</button>
          <button type="button" class="danger-button" @click="confirmRemoveFolder()">确认移除</button>
        </div>
      </article>
    </div>

    <div
      v-if="removeFromFolderConfirmState"
      class="image-detail-modal__dialog-layer"
      @click="closeRemoveFromFolderConfirm()"
    >
      <article class="image-detail-modal__dialog" @click.stop>
        <h4>确认移除</h4>
        <p class="image-detail-modal__dialog-text">{{ removeFromFolderConfirmState.message }}</p>
        <div class="image-detail-modal__dialog-actions">
          <button type="button" class="secondary-button" @click="closeRemoveFromFolderConfirm()">取消</button>
          <button type="button" class="danger-button" @click="confirmRemoveFromFolder()">继续</button>
        </div>
      </article>
    </div>

    <div
      v-if="systemTrashMoveErrorMessage"
      class="image-detail-modal__dialog-layer"
      @click="closeSystemTrashMoveErrorDialog()"
    >
      <article class="image-detail-modal__dialog" @click.stop>
        <h4>移动到系统回收站失败</h4>
        <p class="image-detail-modal__dialog-text">{{ systemTrashMoveErrorMessage }}</p>
        <div class="image-detail-modal__dialog-actions">
          <button type="button" class="primary-button" @click="closeSystemTrashMoveErrorDialog()">知道了</button>
        </div>
      </article>
    </div>

    <div v-if="folderRuleEditor" class="folder-rule-editor-layer" @click="closeFolderRuleEditor()">
      <article class="folder-rule-editor" @click.stop>
        <header class="folder-rule-editor__header">
          <div class="folder-rule-editor__title-wrap">
            <Filter
              class="folder-rule-editor__title-icon"
              theme="outline"
              :size="18"
              :stroke-width="3"
              :fill="['currentColor']"
              aria-hidden="true"
            />
            <h3>编辑规则 · {{ folderRuleEditor.folderName }}</h3>
          </div>
          <button
            type="button"
            class="folder-rule-editor__close"
            title="关闭弹窗"
            aria-label="关闭弹窗"
            @click="closeFolderRuleEditor()"
          >
            <Close theme="outline" :size="18" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
          </button>
        </header>
        <div class="folder-rule-editor__hint">为文件夹创建规则：满足条件的图片将自动加入这个文件夹</div>
        <div class="folder-rule-editor__body">
          <section class="folder-rule-editor__section">
            <div class="folder-rule-editor__section-title">条件列表</div>
            <div class="folder-rule-editor__conditions">
              <div
                v-for="condition in folderRuleEditor.conditions"
                :key="`folder-rule:${condition.id}`"
                class="folder-rule-editor__condition-item"
              >
                <div class="folder-rule-editor__condition-row">
                  <select v-model="condition.logic" class="folder-rule-editor__select">
                    <option value="AND">AND</option>
                    <option value="OR">OR</option>
                    <option value="NOT">NOT</option>
                  </select>
                  <select
                    v-model="condition.source"
                    class="folder-rule-editor__select"
                    @change="onFolderRuleConditionSourceChange(condition)"
                  >
                    <option value="danbooru">自动标签</option>
                    <option value="custom">自定义标签</option>
                    <option value="filename">文件名</option>
                  </select>
                  <template v-if="condition.source === 'custom'">
                    <select v-model="condition.keyword" class="folder-rule-editor__select folder-rule-editor__select--keyword">
                      <option value="">选择已有自定义标签</option>
                      <optgroup v-for="group in folderRuleCustomTagGroups" :key="`folder-rule-custom-group:${group.key}`" :label="group.title">
                        <option
                          v-for="tagText in group.tags"
                          :key="`folder-rule-custom-tag:${group.key}:${tagText}`"
                          :value="tagText"
                        >
                          {{ tagText }}
                        </option>
                      </optgroup>
                    </select>
                  </template>
                  <input
                    v-else
                    :value="condition.keyword"
                    class="folder-rule-editor__input"
                    type="text"
                    :placeholder="
                      condition.source === 'filename'
                        ? '输入文件名关键词'
                        : '输入自动标签关键词（支持联想）'
                    "
                    @focus="condition.source === 'danbooru' ? focusFolderRuleDanbooruCondition(condition) : null"
                    @blur="condition.source === 'danbooru' ? scheduleCloseFolderRuleDanbooruSuggestions() : null"
                    @input="
                      condition.source === 'danbooru'
                        ? onFolderRuleDanbooruKeywordInput(condition, ($event.target as HTMLInputElement).value)
                        : (condition.keyword = ($event.target as HTMLInputElement).value.trim())
                    "
                  />
                  <button
                    type="button"
                    class="folder-rule-editor__remove"
                    :disabled="folderRuleEditor.conditions.length <= 1"
                    @click="removeFolderRuleCondition(condition.id)"
                  >
                    <Delete theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
                    <span>删除</span>
                  </button>
                </div>
                <div
                  v-if="condition.source === 'danbooru' && folderRuleDanbooruActiveConditionId === condition.id"
                  class="folder-rule-editor__suggestions"
                >
                  <button
                    v-for="item in folderRuleDanbooruSuggestions"
                    :key="`folder-rule-suggestion:${condition.id}:${item.tagEn}`"
                    type="button"
                    class="folder-rule-editor__suggestion"
                    @mousedown.prevent="selectFolderRuleDanbooruSuggestion(condition, item)"
                  >
                    <span>{{ item.tagZh || item.tagEn }}</span>
                    <small>{{ item.tagZh ? item.tagEn : '' }}</small>
                  </button>
                  <p v-if="folderRuleDanbooruSuggestLoading" class="folder-rule-editor__placeholder">搜索中...</p>
                  <p
                    v-else-if="condition.keyword && folderRuleDanbooruSuggestions.length === 0"
                    class="folder-rule-editor__placeholder"
                  >
                    暂无匹配标签
                  </p>
                </div>
              </div>
            </div>
            <button type="button" class="secondary-button folder-rule-editor__add" @click="addFolderRuleCondition()">
              <Plus theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
              <span>新增条件</span>
            </button>
          </section>
        </div>
        <footer class="folder-rule-editor__footer">
          <button type="button" class="danger-button folder-rule-editor__delete" @click="deleteFolderRuleDraft()">
            <Delete theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
            <span>删除规则</span>
          </button>
          <div class="folder-rule-editor__footer-actions">
            <button type="button" class="secondary-button" @click="saveFolderRuleDraft(false)">保存规则</button>
            <button type="button" class="primary-button" @click="saveFolderRuleDraft(true)">保存并立即应用</button>
          </div>
        </footer>
      </article>
    </div>

    <div v-if="batchFolderPickerModal" class="batch-action-layer">
      <article class="batch-action-modal" @click.stop>
        <header class="batch-action-modal__header">
          <h3>{{ batchFolderPickerModal.title }}</h3>
          <button
            type="button"
            class="batch-action-modal__close"
            title="关闭弹窗"
            aria-label="关闭弹窗"
            @click="closeBatchFolderPickerModal()"
          >
            <Close theme="outline" :size="18" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
          </button>
        </header>
        <div class="batch-action-modal__body">
          <div class="batch-action-modal__hint">已选 {{ batchSelectedImageIds.length }} 张图片</div>
          <div class="batch-action-modal__folder-list">
            <div
              v-for="folder in folderTree"
              :key="`batch-folder:${folder.id}`"
              class="folder-tree__row"
              :class="{ 'is-active': isBatchFolderTargetSelected(folder.id) }"
              :style="{ paddingLeft: `${8 + folder.depth * 16}px` }"
              @click="onBatchFolderRowClick(folder)"
            >
              <div class="folder-tree__content">
                <component
                  :is="
                    folder.hasChildren ? (folder.isExpanded ? FolderOpen : FolderClose) : isBatchFolderTargetSelected(folder.id) ? FolderOpen : FolderClose
                  "
                  class="folder-tree__folder-icon"
                  theme="outline"
                  :size="16"
                  :stroke-width="3"
                  :fill="['currentColor']"
                  aria-hidden="true"
                />
                <button class="folder-tree__item" type="button">
                  <span class="folder-tree__item-label">{{ folder.name }}</span>
                </button>
              </div>
            </div>
          </div>
        </div>
        <footer class="batch-action-modal__footer">
          <button type="button" class="secondary-button" @click="closeBatchFolderPickerModal()">取消</button>
          <button
            type="button"
            class="primary-button"
            :disabled="batchFolderPickerTargetId === null"
            @click="confirmBatchFolderAction()"
          >
            {{ batchFolderPickerModal.confirmLabel }}
          </button>
        </footer>
      </article>
    </div>

    <div v-if="batchTagModalOpen" class="batch-action-layer">
      <article class="batch-action-modal batch-action-modal--tags" @click.stop>
        <header class="batch-action-modal__header">
          <h3>批量添加标签</h3>
          <button
            type="button"
            class="batch-action-modal__close"
            title="关闭弹窗"
            aria-label="关闭弹窗"
            @click="closeBatchTagModal()"
          >
            <Close theme="outline" :size="18" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
          </button>
        </header>
        <div class="batch-action-modal__body">
          <div class="batch-action-modal__hint">已选 {{ batchSelectedImageIds.length }} 张图片</div>
          <div class="batch-action-modal__pending">
            <div class="batch-action-modal__pending-title">待添加标签</div>
            <div class="batch-action-modal__pending-list">
              <span
                v-for="tag in batchTagPending"
                :key="`batch-pending-tag:${tag.id}`"
                class="gallery-search__chip batch-action-modal__pending-chip"
              >
                <span class="gallery-search__chip-text">{{ tag.label }}</span>
                <small v-if="tag.subLabel" class="batch-action-modal__pending-sub">{{ tag.subLabel }}</small>
                <button
                  type="button"
                  class="gallery-search__chip-remove"
                  aria-label="移除待添加标签"
                  @click.stop="removePendingBatchTag(tag.id)"
                >
                  <CloseSmall theme="outline" :size="12" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
                </button>
              </span>
              <p v-if="batchTagPending.length === 0" class="batch-action-modal__placeholder">暂未添加标签</p>
            </div>
          </div>
          <input
            v-model.trim="batchTagDraft"
            class="batch-action-modal__input"
            type="text"
            placeholder="创建一个新标签或搜索自动标签"
            autocomplete="off"
            @keydown.enter.prevent="void addPendingCustomTagFromDraft()"
          />
          <div class="batch-action-modal__tag-actions">
            <button type="button" class="secondary-button" :disabled="!batchTagDraft" @click="void addPendingCustomTagFromDraft()">
              创建标签
            </button>
          </div>
          <div class="batch-action-modal__existing-tags">
            <div class="batch-action-modal__pending-title">已有标签</div>
            <section class="image-detail-modal__existing-tags-picker batch-action-modal__existing-tags-picker">
              <div
                v-if="tagManagerFolders.length > 0 || tagManagerUnclassifiedTags.length > 0"
                class="image-detail-modal__existing-folder-list"
              >
                <div
                  v-for="folder in tagManagerFolders"
                  :key="`batch-custom-folder:${folder.id}`"
                  class="image-detail-modal__existing-folder"
                >
                  <button
                    type="button"
                    class="image-detail-modal__existing-folder-toggle"
                    @click="toggleBatchTagFolderExpanded(folder.id)"
                  >
                    <span class="image-detail-modal__existing-folder-caret">
                      {{ isBatchTagFolderExpanded(folder.id) ? '▾' : '▸' }}
                    </span>
                    <span class="image-detail-modal__existing-folder-name">{{ folder.name }}</span>
                    <small>{{ folder.tags.length }}</small>
                  </button>
                  <div v-if="isBatchTagFolderExpanded(folder.id)" class="image-detail-modal__existing-tag-list">
                    <button
                      v-for="tagText in folder.tags"
                      :key="`batch-custom-folder-tag:${folder.id}:${tagText}`"
                      type="button"
                      class="gallery-search__chip image-detail-modal__existing-tag-chip"
                      :class="{ 'is-selected': isExistingTagPending(tagText) }"
                      @click="addPendingExistingTag(tagText)"
                    >
                      <span class="gallery-search__chip-text">{{ tagText }}</span>
                    </button>
                    <p v-if="folder.tags.length === 0" class="image-detail-modal__dialog-empty">该文件夹暂无标签</p>
                  </div>
                </div>
                <div v-if="tagManagerUnclassifiedTags.length > 0" class="image-detail-modal__existing-folder">
                  <button
                    type="button"
                    class="image-detail-modal__existing-folder-toggle"
                    @click="toggleBatchTagFolderExpanded(-1)"
                  >
                    <span class="image-detail-modal__existing-folder-caret">
                      {{ isBatchTagFolderExpanded(-1) ? '▾' : '▸' }}
                    </span>
                    <span class="image-detail-modal__existing-folder-name">未分类标签</span>
                    <small>{{ tagManagerUnclassifiedTags.length }}</small>
                  </button>
                  <div v-if="isBatchTagFolderExpanded(-1)" class="image-detail-modal__existing-tag-list">
                    <button
                      v-for="tagText in tagManagerUnclassifiedTags"
                      :key="`batch-custom-unclassified-tag:${tagText}`"
                      type="button"
                      class="gallery-search__chip image-detail-modal__existing-tag-chip"
                      :class="{ 'is-selected': isExistingTagPending(tagText) }"
                      @click="addPendingExistingTag(tagText)"
                    >
                      <span class="gallery-search__chip-text">{{ tagText }}</span>
                    </button>
                  </div>
                </div>
              </div>
              <p v-else class="image-detail-modal__dialog-empty">暂无可选标签</p>
            </section>
          </div>
          <div class="batch-action-modal__tag-list">
            <button
              v-for="item in batchTagSuggestions"
              :key="`batch-tag-suggestion:${item.tagEn}`"
              type="button"
              class="batch-action-modal__tag-option"
              @click="addPendingSupplementTagBySuggestion(item)"
            >
              <span class="batch-action-modal__tag-main">{{ item.tagZh || item.tagEn }}</span>
              <small class="batch-action-modal__tag-sub">{{ item.tagZh ? item.tagEn : '' }}</small>
            </button>
            <p v-if="batchTagSuggestLoading" class="batch-action-modal__placeholder">搜索中...</p>
            <p v-else-if="batchTagDraft && batchTagSuggestions.length === 0" class="batch-action-modal__placeholder">暂无匹配标签</p>
          </div>
        </div>
        <footer class="batch-action-modal__footer">
          <button type="button" class="secondary-button" @click="closeBatchTagModal()">取消</button>
          <button type="button" class="primary-button" :disabled="batchTagPending.length === 0" @click="applyBatchPendingTags()">
            添加以上标签
          </button>
        </footer>
        <div v-if="batchTagCustomConflict" class="image-detail-modal__dialog-layer batch-action-modal__conflict-layer" @click.stop>
          <article class="image-detail-modal__dialog" @click.stop>
            <h4>标签已存在</h4>
            <p class="image-detail-modal__dialog-text">
              已有此自动标签（{{ batchTagCustomConflict.tagZh || batchTagCustomConflict.tagEn }}），进行补充还是新建用户自定义标签？
            </p>
            <div class="image-detail-modal__dialog-actions">
              <button type="button" class="secondary-button" @click="batchTagCustomConflict = null">取消</button>
              <button type="button" class="secondary-button" @click="resolveBatchCustomTagConflict('supplement')">补充</button>
              <button type="button" class="primary-button" @click="resolveBatchCustomTagConflict('custom')">自定义</button>
            </div>
          </article>
        </div>
      </article>
    </div>

    <div
      v-if="tagManagerOpen"
      class="tag-manager-layer"
      @click="handleTagManagerClose()"
    >
      <article
        class="tm-modal"
        @click.stop="
          closeTagManagerTagContextMenu();
          closeTagManagerFolderContextMenu();
        "
      >
        <header class="tm-modal__header">
          <div class="tm-modal__title-wrap">
            <Tag
              class="tm-modal__title-icon"
              theme="outline"
              :size="18"
              :stroke-width="3"
              :fill="['currentColor']"
              aria-hidden="true"
            />
            <span>标签管理</span>
            <span class="tm-modal__total-badge">共 {{ tagManagerTotalCount }} 个标签</span>
          </div>
          <div class="tm-modal__header-actions">
            <div class="tm-search-box">
              <Search
                class="tm-search-box__icon"
                theme="outline"
                :size="14"
                :stroke-width="3"
                :fill="['currentColor']"
                aria-hidden="true"
              />
              <input
                v-model="tagManagerSearchQuery"
                class="tm-search-box__input"
                type="text"
                placeholder="搜索标签..."
              />
              <button
                v-if="tagManagerSearchQuery"
                type="button"
                class="tm-search-box__clear"
                aria-label="清空搜索"
                @click="tagManagerSearchQuery = ''"
              >
                <CloseSmall theme="outline" :size="12" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
              </button>
            </div>
            <button
              class="tm-modal__close"
              type="button"
              title="关闭弹窗"
              aria-label="关闭弹窗"
              @click="handleTagManagerClose()"
            >
              <Close theme="outline" :size="18" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
            </button>
          </div>
        </header>

        <div class="tm-modal__body">
          <aside class="tm-sidebar">
            <button
              type="button"
              class="tm-nav-item"
              :class="{
                'is-active': activeTagManagerFolderId === null,
                'is-drop-target': tagManagerDragOverUnclassified,
              }"
              @click="activeTagManagerFolderId = null"
              @dragover="onTagManagerUnclassifiedDragOver($event)"
              @dragleave="onTagManagerUnclassifiedDragLeave()"
              @drop="onTagManagerUnclassifiedDrop($event)"
            >
              <span class="tm-nav-item__main">
                <Inbox
                  class="tm-nav-item__icon"
                  theme="outline"
                  :size="15"
                  :stroke-width="3"
                  :fill="['currentColor']"
                  aria-hidden="true"
                />
                <span class="tm-nav-item__label">未分类标签</span>
              </span>
              <span class="tm-nav-item__count">{{ tagManagerUnclassifiedTags.length }}</span>
            </button>

            <div class="tm-sidebar__divider"></div>

            <div class="tm-sidebar__section-head">
              <span class="tm-sidebar__section-title">标签文件夹</span>
              <span class="tm-sidebar__section-hint">右键重命名 / 删除</span>
            </div>

            <div class="tm-inline-create">
              <input
                v-model.trim="newTagManagerFolderName"
                class="tm-inline-create__input"
                type="text"
                placeholder="文件夹名称..."
                @keydown.enter.prevent="createTagManagerFolder()"
              />
              <button
                type="button"
                class="tm-inline-create__btn"
                :disabled="isTagManagerLoading || !newTagManagerFolderName.trim()"
                @click="createTagManagerFolder()"
              >
                创建
              </button>
            </div>

            <div class="tm-sidebar__folder-list">
              <template v-for="folder in tagManagerFolders" :key="folder.id">
                <div v-if="tagManagerRenamingFolderId === folder.id" class="tm-folder-rename" @click.stop>
                  <FolderClose
                    class="tm-nav-item__icon"
                    theme="outline"
                    :size="15"
                    :stroke-width="3"
                    :fill="['currentColor']"
                    aria-hidden="true"
                  />
                  <input
                    :ref="setTagManagerRenameInputRef"
                    v-model="tagManagerRenameDraft"
                    class="tm-folder-rename__input"
                    type="text"
                    @keydown.enter.prevent="commitTagManagerFolderRename(folder.id)"
                    @keydown.esc.prevent.stop="cancelTagManagerFolderRename()"
                    @blur="commitTagManagerFolderRename(folder.id)"
                  />
                </div>
                <button
                  v-else
                  type="button"
                  class="tm-nav-item"
                  :class="{
                    'is-active': activeTagManagerFolderId === folder.id,
                    'is-drop-target': tagManagerDragOverFolderId === folder.id,
                  }"
                  @click="activeTagManagerFolderId = folder.id"
                  @contextmenu.prevent.stop="openTagManagerFolderContextMenu(folder.id, $event)"
                  @dragover="onTagManagerFolderDragOver(folder.id, $event)"
                  @dragleave="onTagManagerFolderDragLeave(folder.id)"
                  @drop="onTagManagerFolderDrop(folder.id, $event)"
                >
                  <span class="tm-nav-item__main">
                    <FolderClose
                      class="tm-nav-item__icon"
                      theme="outline"
                      :size="15"
                      :stroke-width="3"
                      :fill="['currentColor']"
                      aria-hidden="true"
                    />
                    <span class="tm-nav-item__label">{{ folder.name }}</span>
                  </span>
                  <span class="tm-nav-item__count">{{ folder.tags.length }}</span>
                </button>
              </template>
              <p v-if="tagManagerFolders.length === 0" class="tm-sidebar__empty">暂无文件夹，可在上方新建</p>
            </div>
          </aside>

          <section class="tm-main">
            <div class="tm-main__head">
              <div class="tm-main__title-group">
                <h3 class="tm-main__title">{{ activeTagManagerFolder ? activeTagManagerFolder.name : '未分类标签' }}</h3>
                <span class="tm-main__count">{{ tagManagerMainBaseTags.length }} 个标签</span>
              </div>
              <p class="tm-main__tip">
                {{
                  activeTagManagerFolder
                    ? '支持拖拽到左侧其他文件夹或「未分类标签」，右键标签可永久删除'
                    : '拖拽到左侧文件夹即可归类，右键标签可永久删除'
                }}
              </p>
            </div>

            <div class="tm-add-bar">
              <input
                v-model.trim="newTagManagerTagText"
                class="tm-add-bar__input"
                type="text"
                :placeholder="
                  activeTagManagerFolder
                    ? `新建标签并加入「${activeTagManagerFolder.name}」...`
                    : '新建未分类标签...'
                "
                @keydown.enter.prevent="handleTagManagerAddTag()"
              />
              <button
                type="button"
                class="tm-add-bar__btn"
                :disabled="isTagManagerLoading || !newTagManagerTagText.trim()"
                @click="handleTagManagerAddTag()"
              >
                <Plus theme="outline" :size="13" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
                <span>{{ activeTagManagerFolder ? '新建并加入' : '新建标签' }}</span>
              </button>
            </div>

            <div class="tm-grid-wrap">
              <div v-if="filteredTagManagerMainTags.length > 0" class="tm-tag-grid">
                <span
                  v-for="tag in filteredTagManagerMainTags"
                  :key="`main-tag:${tag}`"
                  class="tm-tag-chip"
                  draggable="true"
                  @dragstart="startTagManagerTagDrag(tag, $event)"
                  @dragend="endTagManagerTagDrag()"
                  @contextmenu.prevent="openTagManagerTagContextMenu(tag, $event)"
                >
                  <span class="tm-tag-chip__text">{{ tag }}</span>
                  <button
                    v-if="activeTagManagerFolder"
                    type="button"
                    class="tm-tag-chip__remove"
                    title="移出文件夹"
                    aria-label="移出文件夹"
                    @click.stop="unassignTag(tag)"
                  >
                    <CloseSmall theme="outline" :size="12" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
                  </button>
                </span>
              </div>
              <div v-else class="tm-empty-state">
                <Tag
                  class="tm-empty-state__icon"
                  theme="outline"
                  :size="28"
                  :stroke-width="2"
                  :fill="['currentColor']"
                  aria-hidden="true"
                />
                <p class="tm-empty-state__title">
                  {{
                    tagManagerNormalizedQuery
                      ? '没有匹配的标签'
                      : activeTagManagerFolder
                        ? '当前文件夹还没有标签'
                        : '所有标签都已整理完毕'
                  }}
                </p>
                <p class="tm-empty-state__sub">
                  {{
                    tagManagerNormalizedQuery
                      ? '尝试换一个关键词搜索'
                      : activeTagManagerFolder
                        ? '可以在上方直接新建，或从下方未分类池点击 + 快速归类'
                        : '可以在上方创建新的自定义标签'
                  }}
                </p>
              </div>
            </div>

            <div v-if="activeTagManagerFolder && tagManagerUnclassifiedTags.length > 0" class="tm-pool">
              <button
                type="button"
                class="tm-pool__header"
                @click="tagManagerPoolExpanded = !tagManagerPoolExpanded"
              >
                <span class="tm-pool__title-wrap">
                  <Inbox
                    class="tm-pool__icon"
                    theme="outline"
                    :size="14"
                    :stroke-width="3"
                    :fill="['currentColor']"
                    aria-hidden="true"
                  />
                  <span>未分类待整理池</span>
                  <span class="tm-pool__count">{{ filteredTagManagerPoolTags.length }}</span>
                </span>
                <span class="tm-pool__toggle">
                  <span>{{ tagManagerPoolExpanded ? '收起' : '展开快速归类' }}</span>
                  <Up
                    v-if="tagManagerPoolExpanded"
                    theme="outline"
                    :size="13"
                    :stroke-width="3"
                    :fill="['currentColor']"
                    aria-hidden="true"
                  />
                  <Down
                    v-else
                    theme="outline"
                    :size="13"
                    :stroke-width="3"
                    :fill="['currentColor']"
                    aria-hidden="true"
                  />
                </span>
              </button>
              <div v-if="tagManagerPoolExpanded" class="tm-pool__body">
                <div v-if="filteredTagManagerPoolTags.length > 0" class="tm-pool__chips">
                  <span
                    v-for="tag in filteredTagManagerPoolTags"
                    :key="`pool-tag:${tag}`"
                    class="tm-tag-chip tm-tag-chip--pool"
                    draggable="true"
                    @dragstart="startTagManagerTagDrag(tag, $event)"
                    @dragend="endTagManagerTagDrag()"
                    @contextmenu.prevent="openTagManagerTagContextMenu(tag, $event)"
                  >
                    <span class="tm-tag-chip__text">{{ tag }}</span>
                    <button
                      type="button"
                      class="tm-tag-chip__assign"
                      :title="`加入「${activeTagManagerFolder.name}」`"
                      :aria-label="`加入${activeTagManagerFolder.name}`"
                      @click.stop="assignTagToFolder(tag, activeTagManagerFolder.id)"
                    >
                      <Plus theme="outline" :size="12" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
                    </button>
                  </span>
                </div>
                <p v-else class="tm-pool__empty">未分类标签中没有匹配当前搜索的项</p>
              </div>
            </div>
          </section>
        </div>

        <div
          v-if="tagManagerFolderContextMenu"
          class="context-menu"
          :style="tagManagerFolderContextMenuStyle"
          @click.stop
          @contextmenu.prevent
        >
          <button type="button" @click="renameTagManagerFolderFromContextMenu()">
            <Edit class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
            <span>修改名称</span>
          </button>
          <div class="context-menu__divider"></div>
          <button class="is-danger" type="button" @click="deleteTagManagerFolderFromContextMenu()">
            <Delete class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
            <span>删除文件夹</span>
          </button>
        </div>

        <div
          v-if="tagManagerTagContextMenu"
          class="context-menu"
          :style="tagManagerTagContextMenuStyle"
          @click.stop
          @contextmenu.prevent
        >
          <button class="is-danger" type="button" @click="deleteTagManagerTagFromContextMenu()">
            <Delete class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
            <span>删除标签</span>
          </button>
        </div>
      </article>
    </div>

    <div v-if="activeImageDetail" class="image-detail-layer" @click="closeImageDetail()">
      <article class="image-detail-modal" @click.stop="closeImageDetailContextMenu()">
        <button class="image-detail-modal__close" type="button" @click="closeImageDetail()">×</button>
        <div class="image-detail-modal__scroll">
          <div class="image-detail-modal__main">
            <div class="image-detail-modal__media-column">
              <div class="image-detail-modal__media-sticky">
                <div
                  class="image-detail-modal__media"
                  @contextmenu="openImageDetailMenu($event)"
                  @wheel="zoomImageDetailMedia($event)"
                  @pointerdown="startImageDetailMediaDrag($event)"
                  @pointermove="moveImageDetailMediaDrag($event)"
                  @pointerup="finishImageDetailMediaDrag($event)"
                  @pointercancel="finishImageDetailMediaDrag($event)"
                  @dblclick="resetImageDetailMediaTransform()"
                >
                  <img
                    :src="convertFileSrc(activeImageDetail.path)"
                    :alt="activeImageDetail.fileName"
                    :style="imageDetailMediaStyle"
                    draggable="false"
                  />
                </div>
              </div>
            </div>
            <aside class="image-detail-modal__meta">
              <div class="image-detail-modal__meta-scroll">
                <div class="image-detail-modal__meta-stack">
                  <div class="image-detail-modal__info-block">
                    <h3>{{ activeImageDetail.fileName }}</h3>
                    <ImageArtistDetails
                      v-if="artistConfig?.enabled"
                      :key="activeImageDetail.id"
                      :image-id="activeImageDetail.id"
                      :auto-sync-enabled="artistConfig?.autoSyncProfiles ?? true"
                      @browse="showArtistGallery($event)"
                      @changed="onArtistAssignmentChanged"
                      @config-updated="onArtistSettingsSaved"
                    />
                    <div class="image-detail-modal__meta-list">
                      <div class="image-detail-modal__meta-row">
                        <span>尺寸</span>
                        <strong>{{ activeImageDetail.width }} × {{ activeImageDetail.height }}</strong>
                      </div>
                      <div class="image-detail-modal__meta-row">
                        <span>大小</span>
                        <strong>{{ formatFileSize(activeImageDetail.fileSize) }}</strong>
                      </div>
                      <div class="image-detail-modal__meta-row">
                        <span>修改时间</span>
                        <strong>{{ formatTime(activeImageDetail.modifiedAt) }}</strong>
                      </div>
                      <div class="image-detail-modal__meta-row">
                        <span>来源</span>
                        <strong>{{ activeImageDetail.source }}</strong>
                      </div>
                    </div>
                  </div>
                  <section class="detail-tags-card">
                    <div class="detail-tags-group">
                      <div class="detail-tags-group__head">
                        <h4 class="detail-tags-group__title">自定义标签</h4>
                        <button
                          type="button"
                          class="detail-tags-group__add"
                          @click="openImageDetailCustomTagEditor()"
                        >
                          <Plus theme="outline" :size="12" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
                          <span>添加</span>
                        </button>
                      </div>
                      <div class="detail-tags-group__body">
                        <button
                          v-if="activeImageCustomTags.length === 0"
                          type="button"
                          class="detail-tags-empty-pill"
                          @click="openImageDetailCustomTagEditor()"
                        >
                          <Plus theme="outline" :size="12" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
                          <span>暂无自定义标签，点击添加</span>
                        </button>
                        <template v-else>
                          <span
                            v-for="tag in activeImageCustomTags"
                            :key="`custom:${tag.tagText}`"
                            class="detail-tag-pill detail-tag-pill--custom"
                          >
                            <span class="detail-tag-pill__text">{{ tag.tagText }}</span>
                            <button
                              type="button"
                              class="detail-tag-pill__remove"
                              title="移除自定义标签"
                              aria-label="移除自定义标签"
                              @click.stop="removeImageDetailCustomTag(tag.tagText)"
                            >
                              <CloseSmall theme="outline" :size="12" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
                            </button>
                          </span>
                        </template>
                      </div>
                    </div>

                    <div class="detail-tags-card__divider"></div>

                    <div class="detail-tags-group">
                      <div class="detail-tags-group__head">
                        <h4 class="detail-tags-group__title">补充自动标签</h4>
                        <button
                          type="button"
                          class="detail-tags-group__add"
                          @click="openImageDetailSupplementPicker()"
                        >
                          <Plus theme="outline" :size="12" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
                          <span>补充</span>
                        </button>
                      </div>
                      <div class="detail-tags-group__body">
                        <button
                          v-if="activeImageSupplementTags.length === 0"
                          type="button"
                          class="detail-tags-empty-pill"
                          @click="openImageDetailSupplementPicker()"
                        >
                          <Plus theme="outline" :size="12" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
                          <span>暂无补充标签，点击搜索补充</span>
                        </button>
                        <template v-else>
                          <span
                            v-for="tag in activeImageSupplementTags"
                            :key="`supplement:${tag.tagEn}`"
                            class="detail-tag-pill detail-tag-pill--supplement"
                            :title="tag.tagZh && tag.tagZh !== tag.tagEn ? `${tag.tagZh} (${tag.tagEn})` : tag.tagEn"
                          >
                            <span class="detail-tag-pill__text">{{ tag.tagZh || tag.tagEn }}</span>
                            <span v-if="tag.tagZh && tag.tagZh !== tag.tagEn" class="detail-tag-pill__sub">{{ tag.tagEn }}</span>
                            <button
                              type="button"
                              class="detail-tag-pill__remove"
                              title="移除补充标签"
                              aria-label="移除补充标签"
                              @click.stop="removeImageDetailSupplementTag(tag.tagEn)"
                            >
                              <CloseSmall theme="outline" :size="12" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
                            </button>
                          </span>
                        </template>
                      </div>
                    </div>
                  </section>
                  <section class="image-detail-modal__tags">
                    <h4>自动标签</h4>
                    <div v-if="groupedImageTags.length > 0" class="image-detail-modal__tags-scroll">
                      <div
                        v-for="group in groupedImageTags"
                        :key="group.key"
                        class="image-detail-modal__tag-group"
                      >
                        <div class="image-detail-modal__tag-group-title">{{ group.label }}</div>
                        <div class="image-detail-modal__tag-list">
                          <div
                            v-for="tag in group.rows"
                            :key="`${group.key}:${tag.tagEn}`"
                            class="image-detail-modal__tag-item"
                            role="button"
                            tabindex="0"
                            @click="searchByTagFromImageDetail(tag.tagEn, tag.tagZh)"
                            @keydown.enter.prevent="searchByTagFromImageDetail(tag.tagEn, tag.tagZh)"
                            @keydown.space.prevent="searchByTagFromImageDetail(tag.tagEn, tag.tagZh)"
                          >
                            <div class="image-detail-modal__tag-main">{{ tag.tagZh || tag.tagEn }}</div>
                            <div class="image-detail-modal__tag-sub">{{ tag.tagZh ? tag.tagEn : '' }}</div>
                            <div class="image-detail-modal__tag-score">{{ tag.confidence.toFixed(3) }}</div>
                          </div>
                        </div>
                      </div>
                    </div>
                    <p v-else class="image-detail-modal__tags-empty">暂无自动标签</p>
                  </section>
                </div>
              </div>
            </aside>
          </div>
        </div>

        <div
          v-if="imageDetailCustomTagEditorOpen"
          class="image-detail-modal__dialog-layer"
          @click="cancelImageDetailCustomTagEditor()"
        >
          <article class="image-detail-modal__dialog" @click.stop>
            <h4>添加自定义标签</h4>
            <input
              v-model.trim="imageDetailCustomTagDraft"
              class="image-detail-modal__dialog-input"
              type="text"
              placeholder="创建标签"
              @keydown.enter.prevent="submitImageDetailCustomTagDraft()"
            />
            <section class="image-detail-modal__existing-tags-picker">
              <div class="image-detail-modal__existing-tags-title">从已有的标签中选择</div>
              <div
                v-if="tagManagerFolders.length > 0 || tagManagerUnclassifiedTags.length > 0"
                class="image-detail-modal__existing-folder-list"
              >
                <div
                  v-for="folder in tagManagerFolders"
                  :key="`detail-custom-folder:${folder.id}`"
                  class="image-detail-modal__existing-folder"
                >
                  <button
                    type="button"
                    class="image-detail-modal__existing-folder-toggle"
                    @click="toggleImageDetailTagFolderExpanded(folder.id)"
                  >
                    <span class="image-detail-modal__existing-folder-caret">
                      {{ isImageDetailTagFolderExpanded(folder.id) ? '▾' : '▸' }}
                    </span>
                    <span class="image-detail-modal__existing-folder-name">{{ folder.name }}</span>
                    <small>{{ folder.tags.length }}</small>
                  </button>
                  <div v-if="isImageDetailTagFolderExpanded(folder.id)" class="image-detail-modal__existing-tag-list">
                    <button
                      v-for="tagText in folder.tags"
                      :key="`detail-custom-folder-tag:${folder.id}:${tagText}`"
                      type="button"
                      class="gallery-search__chip image-detail-modal__existing-tag-chip"
                      :class="{ 'is-selected': isImageDetailExistingTagSelected(tagText) }"
                      @click="toggleImageDetailExistingTag(tagText)"
                    >
                      <span class="gallery-search__chip-text">{{ tagText }}</span>
                    </button>
                    <p v-if="folder.tags.length === 0" class="image-detail-modal__dialog-empty">该文件夹暂无标签</p>
                  </div>
                </div>
                <div v-if="tagManagerUnclassifiedTags.length > 0" class="image-detail-modal__existing-folder">
                  <button
                    type="button"
                    class="image-detail-modal__existing-folder-toggle"
                    @click="toggleImageDetailTagFolderExpanded(-1)"
                  >
                    <span class="image-detail-modal__existing-folder-caret">
                      {{ isImageDetailTagFolderExpanded(-1) ? '▾' : '▸' }}
                    </span>
                    <span class="image-detail-modal__existing-folder-name">未分类标签</span>
                    <small>{{ tagManagerUnclassifiedTags.length }}</small>
                  </button>
                  <div v-if="isImageDetailTagFolderExpanded(-1)" class="image-detail-modal__existing-tag-list">
                    <button
                      v-for="tagText in tagManagerUnclassifiedTags"
                      :key="`detail-custom-unclassified-tag:${tagText}`"
                      type="button"
                      class="gallery-search__chip image-detail-modal__existing-tag-chip"
                      :class="{ 'is-selected': isImageDetailExistingTagSelected(tagText) }"
                      @click="toggleImageDetailExistingTag(tagText)"
                    >
                      <span class="gallery-search__chip-text">{{ tagText }}</span>
                    </button>
                  </div>
                </div>
              </div>
              <p v-else class="image-detail-modal__dialog-empty">暂无可选标签</p>
            </section>
            <div class="image-detail-modal__dialog-actions">
              <button type="button" class="secondary-button" @click="cancelImageDetailCustomTagEditor()">取消</button>
              <button type="button" class="primary-button" @click="submitImageDetailCustomTagDraft()">添加</button>
            </div>
          </article>
        </div>

        <div
          v-if="imageDetailCustomTagConflict"
          class="image-detail-modal__dialog-layer"
          @click="imageDetailCustomTagConflict = null"
        >
          <article class="image-detail-modal__dialog" @click.stop>
            <h4>标签已存在</h4>
            <p class="image-detail-modal__dialog-text">
              已有此自动标签（{{ imageDetailCustomTagConflict.tagZh || imageDetailCustomTagConflict.tagEn }}），进行补充还是新建用户自定义标签？
            </p>
            <div class="image-detail-modal__dialog-actions">
              <button type="button" class="secondary-button" @click="imageDetailCustomTagConflict = null">取消</button>
              <button type="button" class="secondary-button" @click="resolveImageDetailCustomTagConflict('supplement')">
                补充
              </button>
              <button type="button" class="primary-button" @click="resolveImageDetailCustomTagConflict('custom')">
                自定义
              </button>
            </div>
          </article>
        </div>

        <div
          v-if="imageDetailSupplementPickerOpen"
          class="image-detail-modal__dialog-layer"
          @click="closeImageDetailSupplementPicker()"
        >
          <article class="image-detail-modal__dialog image-detail-modal__dialog--wide" @click.stop>
            <h4>补充自动标签</h4>
            <input
              v-model.trim="imageDetailSupplementQuery"
              class="image-detail-modal__dialog-input"
              type="text"
              placeholder="搜索已有自动标签"
            />
            <div class="image-detail-modal__dialog-list">
              <button
                v-for="item in imageDetailSupplementSuggestions"
                :key="`supplement-pick:${item.tagEn}`"
                type="button"
                class="image-detail-modal__dialog-option image-detail-modal__dialog-option--dual"
                @click="addImageDetailSupplementTag(item)"
              >
                <span class="image-detail-modal__dialog-option-main">{{ item.tagZh || item.tagEn }}</span>
                <span class="image-detail-modal__dialog-option-sub">{{ item.tagZh ? item.tagEn : '' }}</span>
              </button>
              <p
                v-if="!imageDetailSupplementSuggestLoading && imageDetailSupplementQuery && imageDetailSupplementSuggestions.length === 0"
                class="image-detail-modal__dialog-empty"
              >
                未找到可添加的标签
              </p>
              <p v-if="imageDetailSupplementSuggestLoading" class="image-detail-modal__dialog-empty">搜索中...</p>
            </div>
            <div class="image-detail-modal__dialog-actions">
              <button type="button" class="secondary-button" @click="closeImageDetailSupplementPicker()">关闭</button>
            </div>
          </article>
        </div>

        <div
          v-if="imageDetailContextMenu"
          class="context-menu"
          :style="imageDetailContextMenuStyle"
          @click.stop
          @contextmenu.prevent
        >
          <button type="button" @click="favoriteGalleryImageFromDetailMenu(activeImageDetail.id)">
            <Like class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
            <span>加入到我喜爱的</span>
          </button>
          <button type="button" @click="openGalleryImageWithDefaultApp(activeImageDetail.id)">
            <LinkOut class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
            <span>使用默认软件打开</span>
          </button>
        </div>
      </article>
    </div>

    <div
      v-if="galleryImageContextMenu"
      class="context-menu"
      :style="galleryImageContextMenuStyle"
      @click.stop
      @contextmenu.prevent
    >
      <button type="button" @click="openGalleryBatchModeFromContextMenu(galleryImageContextMenu.imageId)">
        <ListCheckbox class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
        <span>批量操作</span>
      </button>
      <button type="button" :disabled="isCopying" @click="copyGalleryImageToClipboard(galleryImageContextMenu.imageId)">
        <Copy class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
        <span>复制</span>
      </button>
      <button type="button" @click="exportGalleryImage(galleryImageContextMenu.imageId)">
        <Export class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
        <span>导出到本地</span>
      </button>
      <button type="button" @click="revealGalleryImageInFileManager(galleryImageContextMenu.imageId)">
        <FolderOpen class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
        <span>在资源管理器中打开</span>
      </button>
      <button type="button" @click="openGalleryImageWithDefaultApp(galleryImageContextMenu.imageId)">
        <LinkOut class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
        <span>使用默认软件打开</span>
      </button>
      <div class="context-menu__divider" aria-hidden="true" />
      <button
        v-if="
          activeUserFolderId === 'all' ||
          activeUserFolderId === 'random' ||
          activeUserFolderId === 'favorites' ||
          activeUserFolderId === 'unclassified'
        "
        class="is-danger"
        type="button"
        @click="removeGalleryImageFromIndex(galleryImageContextMenu.imageId)"
      >
        <Delete class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
        <span>移入回收站</span>
      </button>
      <template v-else-if="activeUserFolderId === 'trash'">
        <button type="button" @click="restoreGalleryImageFromTrash(galleryImageContextMenu.imageId)">
          <Undo class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
          <span>还原</span>
        </button>
        <button
          class="is-danger"
          type="button"
          @click="moveGalleryImageToSystemTrash(galleryImageContextMenu.imageId)"
        >
          <Delete class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
          <span>移动到系统回收站</span>
        </button>
      </template>
      <template v-else>
        <button
          class="is-danger"
          type="button"
          @click="removeGalleryImageFromFolder(galleryImageContextMenu.imageId)"
        >
          <FolderWithdrawal class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
          <span>从文件夹中移除</span>
        </button>
        <button
          class="is-danger"
          type="button"
          @click="removeGalleryImageFromIndex(galleryImageContextMenu.imageId)"
        >
          <Delete class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
          <span>移入回收站</span>
        </button>
      </template>
    </div>

    <div
      v-if="previewBoardItemDrag"
      class="image-drag-preview"
      :style="{ left: `${previewBoardItemDrag.x}px`, top: `${previewBoardItemDrag.y}px` }"
    >
      <img :src="previewBoardItemDrag.thumbnailUrl" alt="" draggable="false" />
      <span
        v-if="previewBoardDragIconKind(previewBoardItemDrag) !== 'none'"
        class="image-drag-preview__copy-icon"
        :class="{
          'is-move': previewBoardDragIconKind(previewBoardItemDrag) === 'move',
          'is-delete': previewBoardDragIconKind(previewBoardItemDrag) === 'delete',
        }"
      >
        {{
          previewBoardDragIconKind(previewBoardItemDrag) === 'delete'
            ? '🗑'
            : previewBoardDragIconKind(previewBoardItemDrag) === 'move'
              ? '→'
              : '+'
        }}
      </span>
    </div>
  </div>
</template>
