<script setup lang="ts">
import { computed, nextTick, ref, toRefs } from 'vue'
import ArtistSettings from './ArtistSettings.vue'
import SettingsBinaryChoice from './SettingsBinaryChoice.vue'
import type { ArtistConfig } from '../types/artists'
import type { FolderImageDropMode, InferenceDevice } from '../composables/useAppSettings'
import type { GpuRuntimeStatus } from '../composables/useGpuRuntime'
import { formatClipImageDevice, type ClipImageDeviceStatus } from '../types/app-state'

function formatGpuBytes(bytes: number) {
  return bytes >= 1024 ** 3 ? (bytes / 1024 ** 3).toFixed(2) + ' GiB' :
    (bytes / 1024 ** 2).toFixed(0) + ' MiB'
}

type LibraryFolder = {
  path: string
}

type UserFolder = {
  id: number
  parentId?: number | null
  name: string
}

type ImageProcessingFailureRecord = {
  id: number
  task: string
  sourcePath: string
  fileName: string
  reason: string
  fullError: string
}

type ThemeMode = 'light' | 'dark'
type ExportDialogMode = 'migration' | 'organized' | null

const exportDialogMode = ref<ExportDialogMode>(null)
const organizedExportScope = ref<'all' | 'selected'>('all')
const selectedOrganizedFolderIds = ref<Set<number>>(new Set())
const processingFailuresExpanded = ref(false)
const processingFailureVisibleLimit = ref(200)
const categories = [
  ['interface', '界面与操作'],
  ['library', '图库与数据'],
  ['scan', '扫描与 AI'],
  ['artists', '画师与来源'],
  ['about', '关于'],
] as const
const category = ref<(typeof categories)[number][0]>('interface')
const scroller = ref<HTMLElement | null>(null)

async function selectCategory(value: typeof category.value) {
  if (category.value === value) return
  category.value = value
  await nextTick()
  if (scroller.value) {
    scroller.value.scrollTop = 0
    props.handlers.onSettingsScroll?.({ target: scroller.value })
  }
}

function openExportDialog(mode: Exclude<ExportDialogMode, null>) {
  exportDialogMode.value = mode
  if (mode === 'organized') {
    organizedExportScope.value = 'all'
    selectedOrganizedFolderIds.value = new Set()
  }
}

function closeExportDialog() {
  exportDialogMode.value = null
}

const props = defineProps<{
  artistConfig: ArtistConfig | null
  sidebarPinned: boolean
  autoHideTitlebarInWindowMode: boolean
  autoFixRightSidebarOnPreview: boolean
  showGalleryScrollbar: boolean
  galleryScrollbarSidebarMode: 'hidden' | 'fixed'
  folderImageDropMode: FolderImageDropMode
  inferenceDevice: InferenceDevice
  gpuRuntimeStatus: GpuRuntimeStatus | null
  gpuRuntimeError: string
  gpuRuntimeBusy: boolean
  gpuRuntimeInstalling: boolean
  gpuRuntimeCancelling: boolean
  wdRequestedDevice?: InferenceDevice | null
  wdActualDevice?: InferenceDevice | null
  wdFallbackReason?: string | null
  clipImageDeviceStatus?: ClipImageDeviceStatus | null
  thumbnailCacheEnabled: boolean
  isThumbnailGenerationRunning: boolean
  isThumbnailGenerationPaused: boolean
  thumbnailProgressText: string
  thumbnailProgressPercent: number
  thumbnailRecentErrors: string[]
  isAtmosphereGenerationRunning: boolean
  isAtmosphereGenerationPaused: boolean
  atmosphereProgressText: string
  atmosphereProgressPercent: number
  atmosphereRecentErrors: string[]
  isColorSignatureGenerationRunning: boolean
  isColorSignatureGenerationPaused: boolean
  colorSignatureProgressText: string
  colorSignatureProgressPercent: number
  colorSignatureRecentErrors: string[]
  autoScanOnStartup: boolean
  isOneClickScanRunning: boolean
  isBackgroundScanRunning: boolean
  isBackgroundScanPaused: boolean
  scanProgressText: string
  scanRecentErrors: string[]
  isNaturalLanguageScanRunning: boolean
  isNaturalLanguageScanPaused: boolean
  naturalLanguageScanProgressText: string
  naturalLanguageScanRecentErrors: string[]
  themeMode: ThemeMode
  appVersion: string
  updateChecking: boolean
  updateAvailable: boolean
  updateLatestVersion: string
  updateStatusText: string
  dataDirectoryPath: string
  dataDirectoryWarning: string
  legacyDataDirectoryPath: string
  isSelectingDataDirectory: boolean
  nextDataDirectoryPath: string
  dataDirectorySelectionNotice: string
  dataDirectorySelectionError: string
  folderPathInput: string
  isPickingFolder: boolean
  isAddingFolder: boolean
  isLoading: boolean
  errorText: string
  folders: LibraryFolder[]
  userFolders: UserFolder[]
  processingFailures: ImageProcessingFailureRecord[]
  handlers: Record<string, (...args: any[]) => any>
}>()

const {
  sidebarPinned, autoHideTitlebarInWindowMode, autoFixRightSidebarOnPreview, showGalleryScrollbar,
  galleryScrollbarSidebarMode, thumbnailCacheEnabled,
  isThumbnailGenerationRunning, isThumbnailGenerationPaused, thumbnailProgressText, thumbnailProgressPercent, thumbnailRecentErrors,
  isAtmosphereGenerationRunning, isAtmosphereGenerationPaused, atmosphereProgressText, atmosphereProgressPercent, atmosphereRecentErrors,
  isColorSignatureGenerationRunning, isColorSignatureGenerationPaused, colorSignatureProgressText, colorSignatureProgressPercent, colorSignatureRecentErrors,
  autoScanOnStartup, isOneClickScanRunning, isBackgroundScanRunning, isBackgroundScanPaused, scanProgressText, scanRecentErrors,
  isNaturalLanguageScanRunning, isNaturalLanguageScanPaused, naturalLanguageScanProgressText, naturalLanguageScanRecentErrors,
  themeMode, appVersion, updateChecking, updateAvailable, updateLatestVersion, updateStatusText,
  dataDirectoryPath, dataDirectoryWarning, legacyDataDirectoryPath, isSelectingDataDirectory, nextDataDirectoryPath,
  dataDirectorySelectionNotice, dataDirectorySelectionError,
  folderPathInput, isPickingFolder, isAddingFolder, isLoading, errorText, folders, userFolders,
  processingFailures, handlers,
} = toRefs(props)

const processingFailureTaskLabels: Record<string, string> = {
  thumbnail: '缩略图',
  wd_tagger: 'WD 标签',
  clip_image: '自然语言向量',
}

const groupedProcessingFailures = computed(() => {
  const groups = new Map<string, {
    sourcePath: string
    fileName: string
    failures: ImageProcessingFailureRecord[]
  }>()
  for (const failure of processingFailures.value) {
    const group = groups.get(failure.sourcePath) ?? {
      sourcePath: failure.sourcePath,
      fileName: failure.fileName || failure.sourcePath,
      failures: [],
    }
    group.failures.push(failure)
    groups.set(failure.sourcePath, group)
  }
  return [...groups.values()]
})

const visibleProcessingFailures = computed(() =>
  groupedProcessingFailures.value.slice(0, processingFailureVisibleLimit.value),
)

function processingFailureTaskLabel(task: string) {
  return processingFailureTaskLabels[task] ?? task
}

function toggleProcessingFailures() {
  processingFailuresExpanded.value = !processingFailuresExpanded.value
}

function showMoreProcessingFailures() {
  processingFailureVisibleLimit.value += 200
}

const userFolderChildren = computed(() => {
  const children = new Map<number | null, UserFolder[]>()
  for (const folder of userFolders.value) {
    const parentId = folder.parentId ?? null
    const list = children.get(parentId) ?? []
    list.push(folder)
    children.set(parentId, list)
  }
  return children
})

const orderedUserFolders = computed(() => {
  const result: Array<UserFolder & { depth: number }> = []
  const visited = new Set<number>()
  const visit = (parentId: number | null, depth: number) => {
    for (const folder of userFolderChildren.value.get(parentId) ?? []) {
      if (visited.has(folder.id)) continue
      visited.add(folder.id)
      result.push({ ...folder, depth })
      visit(folder.id, depth + 1)
    }
  }
  visit(null, 0)
  for (const folder of userFolders.value) {
    if (visited.has(folder.id)) continue
    visited.add(folder.id)
    result.push({ ...folder, depth: 0 })
    visit(folder.id, 1)
  }
  return result
})

function folderDescendantIds(folderId: number) {
  const ids = [folderId]
  const stack = [folderId]
  while (stack.length > 0) {
    const parentId = stack.pop()!
    for (const child of userFolderChildren.value.get(parentId) ?? []) {
      ids.push(child.id)
      stack.push(child.id)
    }
  }
  return ids
}

function folderSelectionState(folderId: number): 'checked' | 'partial' | 'unchecked' {
  const subtree = folderDescendantIds(folderId)
  const selectedCount = subtree.filter((id) => selectedOrganizedFolderIds.value.has(id)).length
  if (selectedCount === 0) return 'unchecked'
  if (selectedCount === subtree.length) return 'checked'
  return 'partial'
}

function toggleOrganizedFolder(folderId: number) {
  const next = new Set(selectedOrganizedFolderIds.value)
  const state = folderSelectionState(folderId)
  for (const id of folderDescendantIds(folderId)) {
    if (state === 'checked') next.delete(id)
    else next.add(id)
  }
  selectedOrganizedFolderIds.value = next
}

function selectedOrganizedFolderRoots() {
  const selected = selectedOrganizedFolderIds.value
  const selectedRoots: number[] = []
  for (const folder of userFolders.value) {
    if (!selected.has(folder.id)) continue
    let parentId = folder.parentId ?? null
    let hasSelectedAncestor = false
    while (parentId !== null) {
      if (selected.has(parentId)) { hasSelectedAncestor = true; break }
      parentId = userFolders.value.find((candidate) => candidate.id === parentId)?.parentId ?? null
    }
    if (!hasSelectedAncestor) selectedRoots.push(folder.id)
  }
  return selectedRoots
}

function excludedOrganizedFolderRoots(selectedRoots: number[]) {
  const selected = selectedOrganizedFolderIds.value
  const excluded: number[] = []
  const walk = (parentId: number) => {
    for (const child of userFolderChildren.value.get(parentId) ?? []) {
      if (!selected.has(child.id)) { excluded.push(child.id); continue }
      walk(child.id)
    }
  }
  for (const rootId of selectedRoots) walk(rootId)
  return excluded
}

function organizedExportSelection() {
  if (organizedExportScope.value === 'all') return { selectedFolderIds: null, excludedFolderIds: null }
  const selectedFolderIds = selectedOrganizedFolderRoots()
  return { selectedFolderIds, excludedFolderIds: excludedOrganizedFolderRoots(selectedFolderIds) }
}
</script>

<template>
  <div class="settings-frame">
    <nav class="settings-nav" aria-label="设置分类">
      <button v-for="[key, title] in categories" :key="key" type="button" :aria-pressed="category === key"
        @click="selectCategory(key)">{{ title }}</button>
    </nav>
    <section ref="scroller" class="settings" @scroll.passive="handlers.onSettingsScroll?.($event)">
    <section v-show="category === 'interface'" class="settings-category" aria-label="界面与操作">
    <h2>界面与操作</h2>

    <SettingsBinaryChoice label="左侧栏常开" :value="sidebarPinned" @change="handlers.setSidebarPinned" />
    <SettingsBinaryChoice
      label="窗口模式下自动隐藏标题行"
      :value="autoHideTitlebarInWindowMode"
      @change="handlers.setAutoHideTitlebarInWindowMode"
    />
    <SettingsBinaryChoice
      label="外观主题"
      :value="themeMode === 'dark'"
      off-label="浅色"
      on-label="深色"
      @change="handlers.setThemeMode($event ? 'dark' : 'light')"
    />
    <SettingsBinaryChoice
      label="预览参考板时自动固定右侧栏"
      :value="autoFixRightSidebarOnPreview"
      @change="handlers.setAutoFixRightSidebarOnPreview"
    />
    <SettingsBinaryChoice label="显示可拖动滚动条" :value="showGalleryScrollbar" @change="handlers.setShowGalleryScrollbar" />

    <div v-if="showGalleryScrollbar" class="settings__segmented-row">
      <span id="gallery-scrollbar-sidebar-label" class="settings__segmented-label">瀑布流右侧栏</span>
      <div class="settings__segmented-control" role="group" aria-labelledby="gallery-scrollbar-sidebar-label">
        <button
          type="button"
          :class="{ 'is-active': galleryScrollbarSidebarMode === 'hidden' }"
          :aria-pressed="galleryScrollbarSidebarMode === 'hidden'"
          @click="handlers.setGalleryScrollbarSidebarMode('hidden')"
        >
          隐藏
        </button>
        <button
          type="button"
          :class="{ 'is-active': galleryScrollbarSidebarMode === 'fixed' }"
          :aria-pressed="galleryScrollbarSidebarMode === 'fixed'"
          @click="handlers.setGalleryScrollbarSidebarMode('fixed')"
        >
          固定
        </button>
      </div>
    </div>

    <div class="settings__segmented-row">
      <span id="folder-image-drop-mode-label" class="settings__segmented-label">拖动图片到文件夹时</span>
      <div class="settings__segmented-control" role="group" aria-labelledby="folder-image-drop-mode-label">
        <button
          type="button"
          :class="{ 'is-active': folderImageDropMode === 'copy' }"
          :aria-pressed="folderImageDropMode === 'copy'"
          @click="handlers.requestFolderImageDropMode('copy')"
        >
          复制
        </button>
        <button
          type="button"
          :class="{ 'is-active': folderImageDropMode === 'move' }"
          :aria-pressed="folderImageDropMode === 'move'"
          @click="handlers.requestFolderImageDropMode('move')"
        >
          移动
        </button>
      </div>
    </div>
    </section>

    <section v-show="category === 'scan'" class="settings-category" aria-label="扫描与 AI">
    <h2>扫描与 AI</h2>
    <SettingsBinaryChoice label="缩略图缓存" :value="thumbnailCacheEnabled" @change="handlers.setThumbnailCacheEnabled" />
    <SettingsBinaryChoice label="启动时自动扫描" :value="autoScanOnStartup" @change="handlers.setAutoScanOnStartup" />
    <div class="settings__segmented-row">
      <span id="inference-device-label" class="settings__segmented-label">AI 推理设备</span>
      <div class="settings__segmented-control" role="group" aria-labelledby="inference-device-label">
        <button
          type="button"
          :class="{ 'is-active': inferenceDevice === 'cpu' }"
          :aria-pressed="inferenceDevice === 'cpu'"
          :disabled="gpuRuntimeBusy"
          @click="handlers.useCpuInference()"
        >
          CPU
        </button>
        <button
          type="button"
          :class="{ 'is-active': inferenceDevice === 'cuda' }"
          :aria-pressed="inferenceDevice === 'cuda'"
          :disabled="gpuRuntimeBusy"
          @click="handlers.detectGpuRuntime()"
        >
          GPU
        </button>
      </div>
    </div>
    <div
      v-if="gpuRuntimeStatus?.message || gpuRuntimeStatus?.source || gpuRuntimeError || wdActualDevice || clipImageDeviceStatus?.actualDevice"
      class="settings__progress-group"
    >
      <p v-if="gpuRuntimeStatus?.source" class="settings__progress" :title="gpuRuntimeStatus.python ?? undefined">
        GPU 来源：{{ gpuRuntimeStatus.source }}
      </p>
      <p v-if="gpuRuntimeStatus?.message" class="settings__progress" role="status">{{ gpuRuntimeStatus.message }}</p>
      <p v-if="gpuRuntimeError" class="settings__progress" role="alert">{{ gpuRuntimeError }}</p>
      <p v-if="wdActualDevice" class="settings__progress" role="status">
        WD 打标实际设备：{{ wdActualDevice === 'cuda' ? 'GPU' : 'CPU' }}
        <span v-if="wdRequestedDevice !== wdActualDevice && wdFallbackReason">（{{ wdFallbackReason }}）</span>
      </p>
      <p v-if="clipImageDeviceStatus?.actualDevice" class="settings__progress" role="status">
        {{ formatClipImageDevice(clipImageDeviceStatus) }}
      </p>
      <template v-if="gpuRuntimeStatus?.kind === 'download'">
        <p class="settings__progress">
          预计下载 {{ formatGpuBytes(gpuRuntimeStatus.downloadBytes) }}，
          建议预留 {{ formatGpuBytes(gpuRuntimeStatus.diskBytes) }} 磁盘空间。
        </p>
        <div class="settings__thumbnail-actions">
          <button class="secondary-button" type="button" :disabled="gpuRuntimeBusy" @click="handlers.installGpuRuntime()">
            下载并启用
          </button>
        </div>
      </template>
      <template v-if="gpuRuntimeInstalling">
        <progress
          v-if="gpuRuntimeStatus && gpuRuntimeStatus.downloadBytes > 0"
          class="gpu-download-progress"
          aria-label="GPU 依赖下载进度"
          :value="gpuRuntimeStatus.downloadedBytes"
          :max="gpuRuntimeStatus.downloadBytes"
        />
        <div class="settings__thumbnail-actions">
          <button class="secondary-button" type="button" :disabled="gpuRuntimeCancelling" @click="handlers.cancelGpuRuntime()">
            {{ gpuRuntimeCancelling ? '正在取消…' : '取消安装' }}
          </button>
        </div>
      </template>
      <div v-if="!gpuRuntimeBusy && ['error', 'cancelled'].includes(gpuRuntimeStatus?.kind ?? '')" class="settings__thumbnail-actions">
        <button class="secondary-button" type="button" @click="handlers.detectGpuRuntime()">重试</button>
      </div>
    </div>

    <div class="settings__thumbnail-actions">
      <button
        class="secondary-button"
        type="button"
        :disabled="isOneClickScanRunning"
        @click="handlers.runOneClickScan()"
      >
        {{ isOneClickScanRunning ? '扫描/创建索引文件中…' : '扫描并创建所有索引文件' }}
      </button>
    </div>

    <div class="settings__thumbnail-actions">
      <button
        class="secondary-button"
        type="button"
        :disabled="!thumbnailCacheEnabled || isThumbnailGenerationRunning"
        @click="handlers.startThumbnailGeneration()"
      >
        开始生成缩略图
      </button>
      <button
        class="secondary-button"
        type="button"
        :disabled="!thumbnailCacheEnabled || !isThumbnailGenerationRunning || isThumbnailGenerationPaused"
        @click="handlers.pauseThumbnailGeneration()"
      >
        暂停
      </button>
      <button
        class="secondary-button"
        type="button"
        :disabled="!thumbnailCacheEnabled || !isThumbnailGenerationRunning || !isThumbnailGenerationPaused"
        @click="handlers.resumeThumbnailGeneration()"
      >
        继续
      </button>
      <button
        class="danger-button"
        type="button"
        :disabled="!thumbnailCacheEnabled || !isThumbnailGenerationRunning"
        @click="handlers.stopThumbnailGeneration()"
      >
        停止
      </button>
      <button
        class="secondary-button"
        type="button"
        :disabled="!thumbnailCacheEnabled || isThumbnailGenerationRunning"
        @click="handlers.rebuildThumbnailCache()"
      >
        重建缩略图缓存
      </button>
      <button
        class="danger-button"
        type="button"
        :disabled="!thumbnailCacheEnabled || isThumbnailGenerationRunning"
        @click="handlers.clearThumbnailCache()"
      >
        清空缩略图缓存
      </button>
    </div>

    <div v-if="thumbnailProgressText" class="settings__progress-group">
      <p class="settings__progress">{{ thumbnailProgressText }}</p>
      <div
        class="settings__progressbar"
        role="progressbar"
        :aria-valuenow="thumbnailProgressPercent"
        aria-valuemin="0"
        aria-valuemax="100"
      >
        <div class="settings__progressbar-fill" :style="{ width: `${thumbnailProgressPercent}%` }" />
      </div>
    </div>
    <div v-if="thumbnailRecentErrors.length > 0" class="settings__scan-errors">
      <p class="settings__scan-errors-title">缩略图最近错误</p>
      <ul>
        <li v-for="(entry, index) in thumbnailRecentErrors" :key="`thumb-${index}-${entry}`">{{ entry }}</li>
      </ul>
    </div>

    <div class="settings__thumbnail-actions">
      <button
        class="secondary-button"
        type="button"
        :disabled="isNaturalLanguageScanRunning"
        @click="handlers.startNaturalLanguageScan()"
      >
        {{ isNaturalLanguageScanRunning ? '自然语言扫描中…' : '开始自然语言扫描' }}
      </button>
      <button
        class="secondary-button"
        type="button"
        :disabled="!isNaturalLanguageScanRunning || isNaturalLanguageScanPaused"
        @click="handlers.pauseNaturalLanguageScan()"
      >
        暂停
      </button>
      <button
        class="secondary-button"
        type="button"
        :disabled="!isNaturalLanguageScanRunning || !isNaturalLanguageScanPaused"
        @click="handlers.resumeNaturalLanguageScan()"
      >
        继续
      </button>
      <button
        class="danger-button"
        type="button"
        :disabled="!isNaturalLanguageScanRunning"
        @click="handlers.stopNaturalLanguageScan()"
      >
        停止
      </button>
    </div>
    <p v-if="naturalLanguageScanProgressText" class="settings__progress">{{ naturalLanguageScanProgressText }}</p>
    <div v-if="naturalLanguageScanRecentErrors.length > 0" class="settings__scan-errors">
      <p class="settings__scan-errors-title">最近自然语言扫描错误</p>
      <ul>
        <li v-for="(entry, index) in naturalLanguageScanRecentErrors" :key="`nl-${index}-${entry}`">
          {{ entry }}
        </li>
      </ul>
    </div>

    <div class="settings__thumbnail-actions">
      <button
        class="secondary-button"
        type="button"
        :disabled="isAtmosphereGenerationRunning"
        @click="handlers.startAtmosphereGeneration()"
      >
        开始计算氛围特征
      </button>
      <button
        class="secondary-button"
        type="button"
        :disabled="!isAtmosphereGenerationRunning || isAtmosphereGenerationPaused"
        @click="handlers.pauseAtmosphereGeneration()"
      >
        暂停
      </button>
      <button
        class="secondary-button"
        type="button"
        :disabled="!isAtmosphereGenerationRunning || !isAtmosphereGenerationPaused"
        @click="handlers.resumeAtmosphereGeneration()"
      >
        继续
      </button>
      <button
        class="danger-button"
        type="button"
        :disabled="!isAtmosphereGenerationRunning"
        @click="handlers.stopAtmosphereGeneration()"
      >
        停止
      </button>
      <button
        class="secondary-button"
        type="button"
        :disabled="isAtmosphereGenerationRunning"
        @click="handlers.rebuildAtmosphereSignatureCache()"
      >
        重建氛围特征
      </button>
    </div>

    <div v-if="atmosphereProgressText" class="settings__progress-group">
      <p class="settings__progress">{{ atmosphereProgressText }}</p>
      <div
        class="settings__progressbar"
        role="progressbar"
        :aria-valuenow="atmosphereProgressPercent"
        aria-valuemin="0"
        aria-valuemax="100"
      >
        <div class="settings__progressbar-fill" :style="{ width: `${atmosphereProgressPercent}%` }" />
      </div>
    </div>
    <div v-if="atmosphereRecentErrors.length > 0" class="settings__scan-errors">
      <p class="settings__scan-errors-title">氛围特征最近错误</p>
      <ul>
        <li v-for="(entry, index) in atmosphereRecentErrors" :key="`atm-${index}-${entry}`">{{ entry }}</li>
      </ul>
    </div>

    <div class="settings__thumbnail-actions">
      <button
        class="secondary-button"
        type="button"
        :disabled="isColorSignatureGenerationRunning"
        @click="handlers.startColorSignatureGeneration()"
      >
        开始计算配色特征
      </button>
      <button
        class="secondary-button"
        type="button"
        :disabled="!isColorSignatureGenerationRunning || isColorSignatureGenerationPaused"
        @click="handlers.pauseColorSignatureGeneration()"
      >
        暂停
      </button>
      <button
        class="secondary-button"
        type="button"
        :disabled="!isColorSignatureGenerationRunning || !isColorSignatureGenerationPaused"
        @click="handlers.resumeColorSignatureGeneration()"
      >
        继续
      </button>
      <button
        class="danger-button"
        type="button"
        :disabled="!isColorSignatureGenerationRunning"
        @click="handlers.stopColorSignatureGeneration()"
      >
        停止
      </button>
      <button
        class="secondary-button"
        type="button"
        :disabled="isColorSignatureGenerationRunning"
        @click="handlers.rebuildColorSignatureCache()"
      >
        重建配色特征
      </button>
    </div>

    <div v-if="colorSignatureProgressText" class="settings__progress-group">
      <p class="settings__progress">{{ colorSignatureProgressText }}</p>
      <div
        class="settings__progressbar"
        role="progressbar"
        :aria-valuenow="colorSignatureProgressPercent"
        aria-valuemin="0"
        aria-valuemax="100"
      >
        <div class="settings__progressbar-fill" :style="{ width: `${colorSignatureProgressPercent}%` }" />
      </div>
    </div>
    <div v-if="colorSignatureRecentErrors.length > 0" class="settings__scan-errors">
      <p class="settings__scan-errors-title">配色特征最近错误</p>
      <ul>
        <li v-for="(entry, index) in colorSignatureRecentErrors" :key="`color-${index}-${entry}`">{{ entry }}</li>
      </ul>
    </div>

    <div class="settings__thumbnail-actions">
      <button
        class="secondary-button"
        type="button"
        :disabled="isBackgroundScanRunning"
        @click="handlers.startScanAllFolders()"
      >
        {{ isBackgroundScanRunning ? '扫描/标注中...' : '开始标注标签' }}
      </button>
      <button
        class="secondary-button"
        type="button"
        :disabled="!isBackgroundScanRunning || isBackgroundScanPaused"
        @click="handlers.pauseScanAllFolders()"
      >
        暂停
      </button>
      <button
        class="secondary-button"
        type="button"
        :disabled="!isBackgroundScanRunning || !isBackgroundScanPaused"
        @click="handlers.resumeScanAllFolders()"
      >
        继续
      </button>
      <button
        class="danger-button"
        type="button"
        :disabled="!isBackgroundScanRunning"
        @click="handlers.stopScanAllFolders()"
      >
        停止
      </button>
    </div>
    <p v-if="scanProgressText" class="settings__progress">{{ scanProgressText }}</p>
    <div v-if="scanRecentErrors.length > 0" class="settings__scan-errors">
      <p class="settings__scan-errors-title">最近扫描错误</p>
      <ul>
        <li v-for="(entry, index) in scanRecentErrors" :key="`${index}-${entry}`">{{ entry }}</li>
      </ul>
    </div>

    <section v-if="processingFailures.length > 0" class="settings__processing-failures">
      <button
        type="button"
        class="settings__processing-failures-toggle"
        :aria-expanded="processingFailuresExpanded"
        @click="toggleProcessingFailures()"
      >
        <span>处理失败的图片（{{ groupedProcessingFailures.length }}）</span>
        <span>{{ processingFailuresExpanded ? '收起' : '展开' }}</span>
      </button>
      <div v-if="processingFailuresExpanded" class="settings__processing-failures-list">
        <article
          v-for="group in visibleProcessingFailures"
          :key="group.sourcePath"
          class="settings__processing-failure"
        >
          <div class="settings__processing-failure-main">
            <strong>{{ group.fileName }}</strong>
            <span class="settings__processing-failure-path" :title="group.sourcePath">
              {{ group.sourcePath }}
            </span>
            <div class="settings__processing-failure-reasons">
              <span
                v-for="failure in group.failures"
                :key="failure.id"
                class="settings__processing-failure-reason"
              >
                {{ processingFailureTaskLabel(failure.task) }}：{{ failure.reason }}
                <button
                  type="button"
                  class="settings__processing-failure-retry"
                  @click="handlers.retryProcessingFailure(failure.id)"
                >
                  重试
                </button>
              </span>
            </div>
          </div>
          <div class="settings__processing-failure-actions">
            <button
              type="button"
              class="secondary-button"
              @click="handlers.copyProcessingFailurePath(group.sourcePath)"
            >
              复制路径
            </button>
            <button
              type="button"
              class="secondary-button"
              @click="handlers.revealProcessingFailurePath(group.sourcePath)"
            >
              定位
            </button>
          </div>
        </article>
        <button
          v-if="visibleProcessingFailures.length < groupedProcessingFailures.length"
          type="button"
          class="secondary-button"
          @click="showMoreProcessingFailures()"
        >
          显示更多
        </button>
      </div>
    </section>

    </section>

    <section v-show="category === 'artists'" class="settings-category" aria-label="画师与来源">
      <h2>画师与来源</h2>
      <ArtistSettings :config="artistConfig" @saved="handlers.onArtistSettingsSaved" @applied="handlers.onArtistRecognitionApplied" />
    </section>

    <section v-show="category === 'about'" class="settings-category" aria-label="关于">
    <h2>关于</h2>
    <div class="settings__export-actions">
      <button
        class="secondary-button"
        type="button"
        :disabled="updateChecking"
        @click="handlers.checkForUpdates()"
      >
        {{ updateChecking ? '检查中…' : '检查更新' }}
      </button>
      <button
        v-if="updateAvailable"
        class="primary-button"
        type="button"
        @click="handlers.openLatestRelease()"
      >
        打开 GitHub
      </button>
      <span class="settings__update-status">
        {{ updateStatusText || `当前版本 ${appVersion}` }}
      </span>
    </div>
    </section>

    <section v-show="category === 'library'" class="settings-category" aria-label="图库与数据">
    <h2>图库与数据</h2>
    <section class="settings-data-group" aria-labelledby="settings-data-directory-heading">
      <h3 id="settings-data-directory-heading">数据目录</h3>
      <div class="settings__data-directory">
        <div class="settings__data-directory-main">
          <span class="settings__data-directory-label">当前使用 · 应用数据库和缓存</span>
          <span class="settings__data-directory-path">{{ dataDirectoryPath || '读取中…' }}</span>
        </div>
        <div class="settings__thumbnail-actions">
          <button class="secondary-button" type="button" :disabled="!dataDirectoryPath" @click="handlers.openDataDirectory()">
            打开数据目录
          </button>
          <button class="secondary-button" type="button" :disabled="!dataDirectoryPath || isSelectingDataDirectory"
            @click="handlers.selectDataDirectory()">
            {{ isSelectingDataDirectory ? '正在选择…' : '选择数据目录' }}
          </button>
        </div>
        <div v-if="nextDataDirectoryPath" class="settings__data-directory-main" role="status">
          <span class="settings__data-directory-restart">下次启动使用 · 请重启 illuTag</span>
          <span class="settings__data-directory-path">{{ nextDataDirectoryPath }}</span>
        </div>
        <p v-if="dataDirectorySelectionNotice" class="settings__progress" role="status">{{ dataDirectorySelectionNotice }}</p>
        <p v-if="dataDirectorySelectionError" class="error" role="alert">{{ dataDirectorySelectionError }}</p>
        <p v-if="dataDirectoryWarning" class="settings__data-directory-warning">{{ dataDirectoryWarning }}</p>
        <p v-if="legacyDataDirectoryPath" class="settings__data-directory-warning">
          检测到旧版 AppData 数据：{{ legacyDataDirectoryPath }}。可通过「选择数据目录」打开。
        </p>
      </div>
    </section>

    <section class="settings-data-group" aria-labelledby="settings-data-export-heading">
      <h3 id="settings-data-export-heading">备份与导出</h3>
      <div class="settings__export-actions">
        <button class="secondary-button" type="button" @click="openExportDialog('migration')">数据迁移备份</button>
        <button class="secondary-button" type="button" @click="openExportDialog('organized')">整理结果导出</button>
      </div>
    </section>

    <section class="settings-data-group" aria-labelledby="settings-source-folders-heading">
    <h3 id="settings-source-folders-heading">图库文件夹 · 原图位置</h3>
    <form class="folder-form" @submit.prevent>
      <input
        :value="folderPathInput"
        class="folder-input"
        type="text"
        placeholder="例如 C:\Users\ASUS\Pictures\Reference"
        autocomplete="off"
        @input="handlers.setFolderPathInput(($event.target as HTMLInputElement).value)"
      />
      <button class="primary-button" type="button" :disabled="isPickingFolder || isAddingFolder" @click="handlers.pickFolder()">
        选择并添加图库文件夹
      </button>
    </form>

    <div v-if="folders.length > 0" class="folder-list">
      <div v-for="folder in folders" :key="folder.path" class="folder-row">
        <span>{{ folder.path }}</span>
        <button
          class="danger-button"
          type="button"
          :disabled="isLoading"
          @click="handlers.removeFolder(folder.path)"
        >
          移除索引
        </button>
      </div>
    </div>
    <div v-else class="empty-panel">还没有图库文件夹。</div>
    </section>
    </section>

    <p v-if="errorText" class="error">{{ errorText }}</p>
    <div v-if="exportDialogMode" class="settings-export-dialog-layer" @click="closeExportDialog()">
      <article class="settings-export-dialog" @click.stop>
        <header class="settings-export-dialog__header">
          <h3>{{ exportDialogMode === 'migration' ? '数据迁移备份' : '整理结果导出' }}</h3>
          <button type="button" class="settings-export-dialog__close" @click="closeExportDialog()">×</button>
        </header>

        <div v-if="exportDialogMode === 'migration'" class="settings-export-dialog__body">
          <p class="settings-export-dialog__lead">
            用于换电脑、重装系统或迁移绿色版目录后继续使用 illuTag。该备份只导出软件配置和索引，不导出原图。
          </p>
          <section class="settings-export-dialog__section">
            <h4>导出内容</h4>
            <p>
              图库路径、图片索引、用户文件夹树、图片-文件夹关系、收藏/回收站状态、自定义标签、标签管理、文件夹规则、参考板和设置。
            </p>
          </section>
          <section class="settings-export-dialog__section">
            <h4>导入方式</h4>
            <p>
              导入时会检查原图库路径是否仍然存在；如果路径变化，需要把旧路径重映射到新电脑上的实际图库路径。
            </p>
          </section>
          <div class="settings-export-dialog__actions">
            <button class="secondary-button" type="button" @click="handlers.importMigrationBackup()">
              导入备份
            </button>
            <button class="primary-button" type="button" @click="handlers.exportMigrationBackup()">
              导出备份
            </button>
          </div>
        </div>

        <div v-else class="settings-export-dialog__body">
          <p class="settings-export-dialog__lead">
            用于不继续使用 illuTag 时，导出一份普通文件夹结构，方便在系统文件管理器或其他软件中继续整理。
          </p>
          <div class="settings-export-dialog__scope-switch">
            <label><input v-model="organizedExportScope" type="radio" value="all" /><span>全部文件夹</span></label>
            <label><input v-model="organizedExportScope" type="radio" value="selected" /><span>指定文件夹</span></label>
          </div>
          <div v-if="organizedExportScope === 'selected'" class="settings-export-dialog__folder-picker">
            <p class="settings-export-dialog__folder-picker-hint">选择父文件夹会包含其子文件夹；取消部分子文件夹后，父文件夹会显示半选状态。</p>
            <label
              v-for="folder in orderedUserFolders"
              :key="`export-folder-${folder.id}`"
              class="settings-export-dialog__folder-row"
              :style="{ paddingLeft: `${10 + folder.depth * 20}px` }"
            >
              <input
                type="checkbox"
                :checked="folderSelectionState(folder.id) === 'checked'"
                :indeterminate="folderSelectionState(folder.id) === 'partial'"
                @change="toggleOrganizedFolder(folder.id)"
              />
              <span>{{ folder.name }}</span>
            </label>
            <p v-if="userFolders.length === 0" class="settings-export-dialog__folder-picker-empty">还没有软件文件夹。</p>
          </div>
          <section class="settings-export-dialog__section">
            <h4>导出规则</h4>
            <p>
              根据软件内用户文件夹树创建本地目录，并把对应图片复制到目录。默认复制，不移动原图。
            </p>
          </section>
          <section class="settings-export-dialog__section">
            <h4>重复图片与清单</h4>
            <p>
              同一图片属于多个文件夹时默认复制多份；同时生成 _illuTag_export_manifest.json，记录原始路径、图片 id 和导出路径。
            </p>
          </section>
          <div class="settings-export-dialog__actions">
            <button
              class="primary-button"
              type="button"
              :disabled="organizedExportScope === 'selected' && selectedOrganizedFolderIds.size === 0"
              @click="handlers.exportOrganizedFolderResult(organizedExportSelection())"
            >
              选择导出目录
            </button>
          </div>
        </div>
      </article>
    </div>
  </section>
  </div>
</template>

<style scoped>
.settings-frame {
  flex: 1;
  min-height: 0;
  min-width: 0;
  display: grid;
  grid-template-columns: 128px minmax(0, 1fr);
  grid-template-rows: auto minmax(0, 1fr);
  container: settings-workspace / inline-size;
}
.settings-nav {
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding: 18px 10px;
  border-inline-end: 1px solid color-mix(in srgb, currentColor 14%, transparent);
}
.settings-nav button {
  flex-shrink: 0;
  text-align: start;
  border: 0;
  border-radius: 6px;
  color: inherit;
  background: transparent;
  padding: 8px 10px;
  font-size: 13px;
  cursor: pointer;
}
.settings-nav button:hover { background: color-mix(in srgb, currentColor 8%, transparent); }
.settings-nav button[aria-pressed="true"] {
  background: color-mix(in srgb, #5788bc 26%, transparent);
  font-weight: 600;
}
.settings-category {
  display: flex;
  flex-direction: column;
  gap: 12px;
  min-width: 0;
  max-width: 920px;
}
.settings-category h2 { margin: 0 0 6px; font-size: 19px; }
.settings-category .folder-list { flex: 0 0 auto; }
.settings-data-group {
  display: grid;
  gap: 10px;
  min-width: 0;
  padding-bottom: 12px;
  border-bottom: 1px solid color-mix(in srgb, currentColor 14%, transparent);
}
.settings-data-group:last-child { border-bottom: 0; }
.settings-data-group h3 { margin: 0; font-size: 15px; }
.settings-data-group .error { margin: 0; }
.settings-frame > .settings-nav,
.settings-frame > .settings { grid-row: 1 / -1; }
:global(.app-shell.is-window-maximized.is-settings-view.is-titlebar-pinned) .settings-frame {
  padding-top: var(--app-titlebar-offset);
}
:global(.app-shell.is-window-maximized.is-settings-view.is-titlebar-pinned) .settings-frame .settings {
  padding-top: 24px;
}
@container settings-workspace (max-width: 570px) {
  .settings-frame > .settings-nav {
    grid-column: 1 / -1;
    grid-row: 1;
    flex-direction: row;
    flex-wrap: wrap;
    border-inline-end: 0;
    border-bottom: 1px solid color-mix(in srgb, currentColor 14%, transparent);
    padding: 6px 12px;
  }
  .settings-frame > .settings { grid-column: 1 / -1; grid-row: 2; padding-inline: 14px; }
}
.gpu-download-progress {
  width: min(260px, 100%);
}
</style>
