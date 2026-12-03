<script setup lang="ts">
import Caution from '@icon-park/vue-next/es/icons/Caution'
import Close from '@icon-park/vue-next/es/icons/Close'
import Copy from '@icon-park/vue-next/es/icons/Copy'
import Down from '@icon-park/vue-next/es/icons/Down'
import Download from '@icon-park/vue-next/es/icons/Download'
import FolderOpen from '@icon-park/vue-next/es/icons/FolderOpen'
import Info from '@icon-park/vue-next/es/icons/Info'
import Lightning from '@icon-park/vue-next/es/icons/Lightning'
import LinkOut from '@icon-park/vue-next/es/icons/LinkOut'
import Platte from '@icon-park/vue-next/es/icons/Platte'
import Plus from '@icon-park/vue-next/es/icons/Plus'
import Refresh from '@icon-park/vue-next/es/icons/Refresh'
import SettingTwo from '@icon-park/vue-next/es/icons/SettingTwo'
import Up from '@icon-park/vue-next/es/icons/Up'
import Upload from '@icon-park/vue-next/es/icons/Upload'
import Write from '@icon-park/vue-next/es/icons/Write'
import { computed, nextTick, ref, toRefs } from 'vue'
import type { FolderImageDropMode, InferenceDevice } from '../composables/useAppSettings'
import type { GpuRuntimeStatus } from '../composables/useGpuRuntime'
import { formatClipImageDevice, type ClipImageDeviceStatus } from '../types/app-state'
import type { ArtistConfig } from '../types/artists'
import { formatDisplayPath } from '../utils/pathDisplay'
import ArtistSettings from './ArtistSettings.vue'
import SettingsSwitch from './SettingsSwitch.vue'

function formatGpuBytes(bytes: number) {
  return bytes >= 1024 ** 3
    ? `${(bytes / 1024 ** 3).toFixed(2)} GiB`
    : `${(bytes / 1024 ** 2).toFixed(0)} MiB`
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
type SettingsCategory = 'interface' | 'library' | 'scan' | 'artists' | 'about'

const exportDialogMode = ref<ExportDialogMode>(null)
const organizedExportScope = ref<'all' | 'selected'>('all')
const selectedOrganizedFolderIds = ref<Set<number>>(new Set())
const processingFailuresExpanded = ref(false)
const processingFailureVisibleLimit = ref(200)
const category = ref<SettingsCategory>('interface')
const scroller = ref<HTMLElement | null>(null)

const categories = [
  { key: 'interface' as const, title: '外观与交互', icon: Platte, badge: '' },
  { key: 'library' as const, title: '图库与数据', icon: FolderOpen, badge: '' },
  { key: 'scan' as const, title: '扫描与 AI', icon: Lightning, badge: '' },
  { key: 'artists' as const, title: '画师识别', icon: Write, badge: '高阶' },
  { key: 'about' as const, title: '关于与更新', icon: Info, badge: '' },
]

async function selectCategory(next: SettingsCategory) {
  if (category.value === next) return
  category.value = next
  await nextTick()
  if (scroller.value) {
    scroller.value.scrollTop = 0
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
  artistConfig,
  sidebarPinned,
  autoHideTitlebarInWindowMode,
  autoFixRightSidebarOnPreview,
  showGalleryScrollbar,
  galleryScrollbarSidebarMode,
  thumbnailCacheEnabled,
  isThumbnailGenerationRunning,
  isThumbnailGenerationPaused,
  thumbnailProgressText,
  thumbnailProgressPercent,
  thumbnailRecentErrors,
  isAtmosphereGenerationRunning,
  isAtmosphereGenerationPaused,
  atmosphereProgressText,
  atmosphereProgressPercent,
  atmosphereRecentErrors,
  isColorSignatureGenerationRunning,
  isColorSignatureGenerationPaused,
  colorSignatureProgressText,
  colorSignatureProgressPercent,
  colorSignatureRecentErrors,
  autoScanOnStartup,
  isOneClickScanRunning,
  isBackgroundScanRunning,
  isBackgroundScanPaused,
  scanProgressText,
  scanRecentErrors,
  isNaturalLanguageScanRunning,
  isNaturalLanguageScanPaused,
  naturalLanguageScanProgressText,
  naturalLanguageScanRecentErrors,
  themeMode,
  appVersion,
  updateChecking,
  updateAvailable,
  updateStatusText,
  dataDirectoryPath,
  dataDirectoryWarning,
  legacyDataDirectoryPath,
  isSelectingDataDirectory,
  nextDataDirectoryPath,
  dataDirectorySelectionNotice,
  dataDirectorySelectionError,
  folderPathInput,
  isPickingFolder,
  isAddingFolder,
  isLoading,
  errorText,
  folders,
  userFolders,
  processingFailures,
  handlers,
} = toRefs(props)

const processingFailureTaskLabels: Record<string, string> = {
  thumbnail: '缩略图',
  wd_tagger: 'WD 标签',
  clip_image: '自然语言向量',
}

const groupedProcessingFailures = computed(() => {
  const groups = new Map<
    string,
    {
      sourcePath: string
      fileName: string
      failures: ImageProcessingFailureRecord[]
    }
  >()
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
      if (selected.has(parentId)) {
        hasSelectedAncestor = true
        break
      }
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
      if (!selected.has(child.id)) {
        excluded.push(child.id)
        continue
      }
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
  <div class="settings-modal-layer" @click.self="handlers.closeSettings?.()">
    <section class="settings-modal" role="dialog" aria-modal="true" aria-label="设置">
      <header class="settings-modal__header">
        <div class="settings-modal__title-wrap">
          <SettingTwo
            class="settings-modal__header-icon"
            theme="outline"
            :size="20"
            :stroke-width="3"
            :fill="['currentColor']"
            aria-hidden="true"
          />
          <span class="settings-modal__title">设置</span>
          <span class="settings-modal__version">v{{ appVersion }}</span>
        </div>
        <button
          type="button"
          class="settings-modal__close"
          title="关闭设置"
          aria-label="关闭设置"
          @click="handlers.closeSettings?.()"
        >
          <Close theme="outline" :size="18" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
        </button>
      </header>

      <div class="settings-modal__body">
        <nav class="settings-nav" aria-label="设置分类">
          <template v-for="item in categories" :key="item.key">
            <div v-if="item.key === 'about'" class="settings-nav__divider" aria-hidden="true" />
            <button
              type="button"
              class="settings-nav__item"
              :class="{ 'is-active': category === item.key }"
              :aria-pressed="category === item.key"
              @click="selectCategory(item.key)"
            >
              <span class="settings-nav__item-main">
                <component
                  :is="item.icon"
                  theme="outline"
                  :size="18"
                  :stroke-width="3"
                  :fill="['currentColor']"
                  aria-hidden="true"
                />
                <span>{{ item.title }}</span>
              </span>
              <span v-if="item.badge" class="settings-nav__badge">{{ item.badge }}</span>
            </button>
          </template>
        </nav>

        <div ref="scroller" class="settings-modal__content">
          <!-- 1. 外观与交互 -->
          <section v-show="category === 'interface'" class="settings-category" aria-label="外观与交互">
            <div class="settings-category__head">
              <h2>外观与交互</h2>
              <p>调整窗口外观、侧栏固定行为与瀑布流操作手感</p>
            </div>

            <div class="settings-card settings-card--divided">
              <div class="settings-switch-row">
                <div class="settings-switch-row__copy">
                  <span id="settings-theme-label" class="settings-switch-row__title">外观主题</span>
                  <p class="settings-switch-row__desc">切换软件浅色与深色皮肤</p>
                </div>
                <div class="settings__segmented-control" role="group" aria-labelledby="settings-theme-label">
                  <button
                    type="button"
                    :class="{ 'is-active': themeMode === 'light' }"
                    :aria-pressed="themeMode === 'light'"
                    @click="handlers.setThemeMode('light')"
                  >
                    浅色
                  </button>
                  <button
                    type="button"
                    :class="{ 'is-active': themeMode === 'dark' }"
                    :aria-pressed="themeMode === 'dark'"
                    @click="handlers.setThemeMode('dark')"
                  >
                    深色
                  </button>
                </div>
              </div>

              <SettingsSwitch
                label="左侧栏常开"
                description="固定显示图库与文件夹导航，无需鼠标贴边唤出"
                :checked="sidebarPinned"
                @change="handlers.setSidebarPinned"
              />

              <SettingsSwitch
                label="窗口模式下自动隐藏标题行"
                description="获得更大的纯看图视野，鼠标移到顶部自动显示"
                :checked="autoHideTitlebarInWindowMode"
                @change="handlers.setAutoHideTitlebarInWindowMode"
              />
            </div>

            <div class="settings-card settings-card--divided">
              <SettingsSwitch
                label="开启预览参考板时自动固定右侧栏"
                description="方便一边看图库一边把参考图直接拖进预览区"
                :checked="autoFixRightSidebarOnPreview"
                @change="handlers.setAutoFixRightSidebarOnPreview"
              />

              <SettingsSwitch
                label="显示可拖动滚动条"
                description="大库浏览时快速拖动定位位置"
                :checked="showGalleryScrollbar"
                @change="handlers.setShowGalleryScrollbar"
              />

              <div v-if="showGalleryScrollbar" class="settings-switch-row">
                <div class="settings-switch-row__copy">
                  <span id="gallery-scrollbar-sidebar-label" class="settings-switch-row__title">瀑布流右侧栏</span>
                  <p class="settings-switch-row__desc">启用拖动滚动条时是否保留右侧栏</p>
                </div>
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

              <div class="settings-switch-row">
                <div class="settings-switch-row__copy">
                  <span id="folder-image-drop-mode-label" class="settings-switch-row__title">拖动图片到文件夹时</span>
                  <p class="settings-switch-row__desc">决定拖入其他软件文件夹时默认保留原处还是移走</p>
                </div>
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
            </div>
          </section>

          <!-- 2. 图库与数据 -->
          <section v-show="category === 'library'" class="settings-category" aria-label="图库与数据">
            <div class="settings-category__head">
              <h2>图库与数据</h2>
              <p>管理原图扫描目录、数据库存放位置与迁移备份</p>
            </div>

            <div class="settings-card settings-card--padded">
              <div class="settings-card__title">图库文件夹 · 原图位置</div>
              <form class="folder-form" @submit.prevent>
                <input
                  :value="folderPathInput"
                  class="folder-input"
                  type="text"
                  placeholder="例如 C:\Users\ASUS\Pictures\Reference"
                  autocomplete="off"
                  @input="handlers.setFolderPathInput(($event.target as HTMLInputElement).value)"
                />
                <button
                  class="primary-button"
                  type="button"
                  :disabled="isPickingFolder || isAddingFolder"
                  @click="handlers.pickFolder()"
                >
                  <Plus theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
                  <span>选择并添加图库文件夹</span>
                </button>
              </form>

              <div v-if="folders.length > 0" class="folder-list">
                <div v-for="folder in folders" :key="folder.path" class="folder-row">
                  <span>{{ formatDisplayPath(folder.path) }}</span>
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
            </div>

            <div class="settings-card settings-card--padded">
              <div class="settings-card__title">数据目录（应用数据库和缓存）</div>
              <span class="settings__data-directory-path">{{ formatDisplayPath(dataDirectoryPath) || '读取中…' }}</span>
              <div class="settings__thumbnail-actions">
                <button
                  class="secondary-button"
                  type="button"
                  :disabled="!dataDirectoryPath"
                  @click="handlers.openDataDirectory()"
                >
                  <FolderOpen theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
                  <span>打开数据目录</span>
                </button>
                <button
                  class="secondary-button"
                  type="button"
                  :disabled="!dataDirectoryPath || isSelectingDataDirectory"
                  @click="handlers.selectDataDirectory()"
                >
                  <FolderOpen theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
                  <span>{{ isSelectingDataDirectory ? '正在选择…' : '选择数据目录' }}</span>
                </button>
              </div>
              <div v-if="nextDataDirectoryPath" class="settings__data-directory-main" role="status">
                <span class="settings__data-directory-restart">下次启动使用 · 请重启 illuTag</span>
                <span class="settings__data-directory-path">{{ formatDisplayPath(nextDataDirectoryPath) }}</span>
              </div>
              <p v-if="dataDirectorySelectionNotice" class="settings__progress" role="status">
                {{ dataDirectorySelectionNotice }}
              </p>
              <p v-if="dataDirectorySelectionError" class="error" role="alert">{{ dataDirectorySelectionError }}</p>
              <p v-if="dataDirectoryWarning" class="settings__data-directory-warning">{{ dataDirectoryWarning }}</p>
              <p v-if="legacyDataDirectoryPath" class="settings__data-directory-warning">
                检测到旧版 AppData 数据：{{ formatDisplayPath(legacyDataDirectoryPath) }}。可通过「选择数据目录」打开。
              </p>
            </div>

            <div class="settings-card settings-card--padded settings-card--inline">
              <div>
                <div class="settings-card__title">备份与导出</div>
                <p class="settings-card__subtitle">换机迁移配置索引，或导出为普通系统文件夹</p>
              </div>
              <div class="settings__export-actions">
                <button class="secondary-button" type="button" @click="openExportDialog('migration')">
                  <Download theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
                  <span>数据迁移备份</span>
                </button>
                <button class="secondary-button" type="button" @click="openExportDialog('organized')">
                  <Upload theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
                  <span>整理结果导出</span>
                </button>
              </div>
            </div>
          </section>

          <!-- 3. 扫描与 AI -->
          <section v-show="category === 'scan'" class="settings-category" aria-label="扫描与 AI">
            <div class="settings-category__head">
              <h2>扫描与 AI</h2>
              <p>推荐先按需配置推理设备，再直接点击“一键标注”或分项执行索引任务</p>
            </div>

            <div class="settings-card settings-card--divided">
              <div class="settings-switch-row">
                <div class="settings-switch-row__copy">
                  <span id="inference-device-label" class="settings-switch-row__title">AI 推理设备</span>
                  <p class="settings-switch-row__desc">WD 自动打标与自然语言搜图共用 GPU 运行时</p>
                </div>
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
                v-if="
                  gpuRuntimeStatus?.message ||
                  gpuRuntimeStatus?.source ||
                  gpuRuntimeError ||
                  wdActualDevice ||
                  clipImageDeviceStatus?.actualDevice
                "
                class="settings-gpu-status"
              >
                <p v-if="gpuRuntimeStatus?.source" class="settings__progress" :title="gpuRuntimeStatus.python ?? undefined">
                  GPU 来源：{{ gpuRuntimeStatus.source }}
                </p>
                <p v-if="gpuRuntimeStatus?.message" class="settings__progress" role="status">
                  {{ gpuRuntimeStatus.message }}
                </p>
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
                    <button
                      class="secondary-button"
                      type="button"
                      :disabled="gpuRuntimeBusy"
                      @click="handlers.installGpuRuntime()"
                    >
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
                    <button
                      class="secondary-button"
                      type="button"
                      :disabled="gpuRuntimeCancelling"
                      @click="handlers.cancelGpuRuntime()"
                    >
                      {{ gpuRuntimeCancelling ? '正在取消…' : '取消安装' }}
                    </button>
                  </div>
                </template>
                <div
                  v-if="!gpuRuntimeBusy && ['error', 'cancelled'].includes(gpuRuntimeStatus?.kind ?? '')"
                  class="settings__thumbnail-actions"
                >
                  <button class="secondary-button" type="button" @click="handlers.detectGpuRuntime()">重试</button>
                </div>
              </div>

              <SettingsSwitch
                label="启动时自动扫描"
                description="打开软件时自动检查图库文件夹的新增图片"
                :checked="autoScanOnStartup"
                @change="handlers.setAutoScanOnStartup"
              />

              <SettingsSwitch
                label="启用缩略图缓存"
                description="显著提升瀑布流滑动流畅度"
                :checked="thumbnailCacheEnabled"
                @change="handlers.setThumbnailCacheEnabled"
              />
            </div>

            <!-- 一键标注高亮卡片 -->
            <div class="settings-card settings-card--highlight">
              <div>
                <div class="settings-card__title">一键标注</div>
                <p class="settings-card__subtitle">按顺序自动完成缩略图、自然语言、氛围、配色与标签标注</p>
              </div>
              <button
                class="primary-button settings-one-click-btn"
                type="button"
                :disabled="isOneClickScanRunning"
                @click="handlers.runOneClickScan()"
              >
                <Lightning theme="outline" :size="17" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
                <span>{{ isOneClickScanRunning ? '一键标注中…' : '一键标注' }}</span>
              </button>
            </div>

            <!-- 5 项索引任务紧凑列表 -->
            <div class="settings-card settings-card--divided">
              <!-- 任务 1：缩略图缓存 -->
              <div class="settings-task-row">
                <div class="settings-task-row__main">
                  <div>
                    <div class="settings-card__title">缩略图缓存</div>
                    <p class="settings-card__subtitle">预生成瀑布流展示用的轻量缩略图</p>
                  </div>
                  <div class="settings__thumbnail-actions">
                    <button
                      v-if="!isThumbnailGenerationRunning"
                      class="secondary-button"
                      type="button"
                      :disabled="!thumbnailCacheEnabled"
                      @click="handlers.startThumbnailGeneration()"
                    >
                      开始生成
                    </button>
                    <template v-else>
                      <button
                        class="secondary-button"
                        type="button"
                        :disabled="!thumbnailCacheEnabled || isThumbnailGenerationPaused"
                        @click="handlers.pauseThumbnailGeneration()"
                      >
                        暂停
                      </button>
                      <button
                        class="secondary-button"
                        type="button"
                        :disabled="!thumbnailCacheEnabled || !isThumbnailGenerationPaused"
                        @click="handlers.resumeThumbnailGeneration()"
                      >
                        继续
                      </button>
                      <button
                        class="danger-button"
                        type="button"
                        :disabled="!thumbnailCacheEnabled"
                        @click="handlers.stopThumbnailGeneration()"
                      >
                        停止
                      </button>
                    </template>
                    <button
                      class="secondary-button"
                      type="button"
                      :disabled="!thumbnailCacheEnabled || isThumbnailGenerationRunning"
                      @click="handlers.rebuildThumbnailCache()"
                    >
                      重建
                    </button>
                    <button
                      class="danger-button"
                      type="button"
                      :disabled="!thumbnailCacheEnabled || isThumbnailGenerationRunning"
                      @click="handlers.clearThumbnailCache()"
                    >
                      清空
                    </button>
                  </div>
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
                    <li v-for="(entry, index) in thumbnailRecentErrors" :key="`thumb-${index}-${entry}`">
                      {{ entry }}
                    </li>
                  </ul>
                </div>
              </div>

              <!-- 任务 2：WD 自动标签 -->
              <div class="settings-task-row">
                <div class="settings-task-row__main">
                  <div>
                    <div class="settings-card__title">WD 自动标签</div>
                    <p class="settings-card__subtitle">识别角色与通用 Danbooru 标签</p>
                  </div>
                  <div class="settings__thumbnail-actions">
                    <button
                      v-if="!isBackgroundScanRunning"
                      class="secondary-button"
                      type="button"
                      @click="handlers.startScanAllFolders()"
                    >
                      开始标注
                    </button>
                    <template v-else>
                      <button
                        class="secondary-button"
                        type="button"
                        :disabled="isBackgroundScanPaused"
                        @click="handlers.pauseScanAllFolders()"
                      >
                        暂停
                      </button>
                      <button
                        class="secondary-button"
                        type="button"
                        :disabled="!isBackgroundScanPaused"
                        @click="handlers.resumeScanAllFolders()"
                      >
                        继续
                      </button>
                      <button class="danger-button" type="button" @click="handlers.stopScanAllFolders()">停止</button>
                    </template>
                  </div>
                </div>
                <p v-if="scanProgressText" class="settings__progress">{{ scanProgressText }}</p>
                <div v-if="scanRecentErrors.length > 0" class="settings__scan-errors">
                  <p class="settings__scan-errors-title">最近扫描错误</p>
                  <ul>
                    <li v-for="(entry, index) in scanRecentErrors" :key="`${index}-${entry}`">{{ entry }}</li>
                  </ul>
                </div>
              </div>

              <!-- 任务 3：自然语言与以图搜图 -->
              <div class="settings-task-row">
                <div class="settings-task-row__main">
                  <div>
                    <div class="settings-card__title">自然语言与以图搜图（Chinese-CLIP）</div>
                    <p class="settings-card__subtitle">为语义搜索与以图搜图建立本地图像向量</p>
                  </div>
                  <div class="settings__thumbnail-actions">
                    <button
                      v-if="!isNaturalLanguageScanRunning"
                      class="secondary-button"
                      type="button"
                      @click="handlers.startNaturalLanguageScan()"
                    >
                      开始扫描
                    </button>
                    <template v-else>
                      <button
                        class="secondary-button"
                        type="button"
                        :disabled="isNaturalLanguageScanPaused"
                        @click="handlers.pauseNaturalLanguageScan()"
                      >
                        暂停
                      </button>
                      <button
                        class="secondary-button"
                        type="button"
                        :disabled="!isNaturalLanguageScanPaused"
                        @click="handlers.resumeNaturalLanguageScan()"
                      >
                        继续
                      </button>
                      <button class="danger-button" type="button" @click="handlers.stopNaturalLanguageScan()">停止</button>
                    </template>
                  </div>
                </div>
                <p v-if="naturalLanguageScanProgressText" class="settings__progress">
                  {{ naturalLanguageScanProgressText }}
                </p>
                <div v-if="naturalLanguageScanRecentErrors.length > 0" class="settings__scan-errors">
                  <p class="settings__scan-errors-title">最近自然语言扫描错误</p>
                  <ul>
                    <li v-for="(entry, index) in naturalLanguageScanRecentErrors" :key="`nl-${index}-${entry}`">
                      {{ entry }}
                    </li>
                  </ul>
                </div>
              </div>

              <!-- 任务 4：氛围特征 -->
              <div class="settings-task-row">
                <div class="settings-task-row__main">
                  <div>
                    <div class="settings-card__title">氛围特征</div>
                    <p class="settings-card__subtitle">用于按光影对比与画面氛围搜相似图</p>
                  </div>
                  <div class="settings__thumbnail-actions">
                    <button
                      v-if="!isAtmosphereGenerationRunning"
                      class="secondary-button"
                      type="button"
                      @click="handlers.startAtmosphereGeneration()"
                    >
                      开始计算
                    </button>
                    <template v-else>
                      <button
                        class="secondary-button"
                        type="button"
                        :disabled="isAtmosphereGenerationPaused"
                        @click="handlers.pauseAtmosphereGeneration()"
                      >
                        暂停
                      </button>
                      <button
                        class="secondary-button"
                        type="button"
                        :disabled="!isAtmosphereGenerationPaused"
                        @click="handlers.resumeAtmosphereGeneration()"
                      >
                        继续
                      </button>
                      <button class="danger-button" type="button" @click="handlers.stopAtmosphereGeneration()">停止</button>
                    </template>
                    <button
                      class="secondary-button"
                      type="button"
                      :disabled="isAtmosphereGenerationRunning"
                      @click="handlers.rebuildAtmosphereSignatureCache()"
                    >
                      重建
                    </button>
                  </div>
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
                    <li v-for="(entry, index) in atmosphereRecentErrors" :key="`atm-${index}-${entry}`">
                      {{ entry }}
                    </li>
                  </ul>
                </div>
              </div>

              <!-- 任务 5：配色特征 -->
              <div class="settings-task-row">
                <div class="settings-task-row__main">
                  <div>
                    <div class="settings-card__title">配色特征</div>
                    <p class="settings-card__subtitle">用于按主色调与配色组合搜相似图</p>
                  </div>
                  <div class="settings__thumbnail-actions">
                    <button
                      v-if="!isColorSignatureGenerationRunning"
                      class="secondary-button"
                      type="button"
                      @click="handlers.startColorSignatureGeneration()"
                    >
                      开始计算
                    </button>
                    <template v-else>
                      <button
                        class="secondary-button"
                        type="button"
                        :disabled="isColorSignatureGenerationPaused"
                        @click="handlers.pauseColorSignatureGeneration()"
                      >
                        暂停
                      </button>
                      <button
                        class="secondary-button"
                        type="button"
                        :disabled="!isColorSignatureGenerationPaused"
                        @click="handlers.resumeColorSignatureGeneration()"
                      >
                        继续
                      </button>
                      <button class="danger-button" type="button" @click="handlers.stopColorSignatureGeneration()">
                        停止
                      </button>
                    </template>
                    <button
                      class="secondary-button"
                      type="button"
                      :disabled="isColorSignatureGenerationRunning"
                      @click="handlers.rebuildColorSignatureCache()"
                    >
                      重建
                    </button>
                  </div>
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
                    <li v-for="(entry, index) in colorSignatureRecentErrors" :key="`color-${index}-${entry}`">
                      {{ entry }}
                    </li>
                  </ul>
                </div>
              </div>
            </div>

            <!-- 处理失败的图片 -->
            <section v-if="processingFailures.length > 0" class="settings__processing-failures">
              <button
                type="button"
                class="settings__processing-failures-toggle"
                :aria-expanded="processingFailuresExpanded"
                @click="toggleProcessingFailures()"
              >
                <span class="settings__processing-failures-title">
                  <Caution theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
                  <span>处理失败的图片（{{ groupedProcessingFailures.length }}）</span>
                </span>
                <span class="settings__processing-failures-chevron">
                  <span>{{ processingFailuresExpanded ? '收起' : '展开' }}</span>
                  <Up
                    v-if="processingFailuresExpanded"
                    theme="outline"
                    :size="15"
                    :stroke-width="3"
                    :fill="['currentColor']"
                    aria-hidden="true"
                  />
                  <Down
                    v-else
                    theme="outline"
                    :size="15"
                    :stroke-width="3"
                    :fill="['currentColor']"
                    aria-hidden="true"
                  />
                </span>
              </button>
              <div v-if="processingFailuresExpanded" class="settings__processing-failures-list">
                <article
                  v-for="group in visibleProcessingFailures"
                  :key="group.sourcePath"
                  class="settings__processing-failure"
                >
                  <div class="settings__processing-failure-main">
                    <strong>{{ group.fileName }}</strong>
                    <span class="settings__processing-failure-path" :title="formatDisplayPath(group.sourcePath)">
                      {{ formatDisplayPath(group.sourcePath) }}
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
                      <Copy theme="outline" :size="15" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
                      <span>复制路径</span>
                    </button>
                    <button
                      type="button"
                      class="secondary-button"
                      @click="handlers.revealProcessingFailurePath(group.sourcePath)"
                    >
                      <FolderOpen theme="outline" :size="15" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
                      <span>定位</span>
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

          <!-- 4. 画师识别 -->
          <section v-show="category === 'artists'" class="settings-category" aria-label="画师识别">
            <div class="settings-category__head">
              <h2>画师识别</h2>
              <p>从本地文件名自动解析 X（Twitter）画师 ID，并可后台慢速同步昵称与头像</p>
            </div>
            <ArtistSettings
              :config="artistConfig"
              @saved="handlers.onArtistSettingsSaved?.($event)"
              @applied="handlers.onArtistRecognitionApplied?.()"
            />
          </section>

          <!-- 5. 关于与更新 -->
          <section v-show="category === 'about'" class="settings-category" aria-label="关于与更新">
            <div class="settings-category__head">
              <h2>关于与更新</h2>
              <p>illuTag — 面向创作者的本地参考图整理与 AI 搜图工具</p>
            </div>

            <div class="settings-card settings-card--padded settings-card--inline">
              <div>
                <div class="settings-card__title">当前版本 v{{ appVersion }}</div>
                <p class="settings-card__subtitle">{{ updateStatusText || '点击检查 GitHub Releases 最新版本' }}</p>
              </div>
              <div class="settings__export-actions">
                <button
                  class="secondary-button"
                  type="button"
                  :disabled="updateChecking"
                  @click="handlers.checkForUpdates()"
                >
                  <Refresh theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
                  <span>{{ updateChecking ? '检查中…' : '检查更新' }}</span>
                </button>
                <button
                  v-if="updateAvailable"
                  class="primary-button"
                  type="button"
                  @click="handlers.openLatestRelease()"
                >
                  <LinkOut theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
                  <span>打开 GitHub</span>
                </button>
              </div>
            </div>
          </section>

          <p v-if="errorText" class="error">{{ errorText }}</p>
        </div>
      </div>
    </section>

    <div v-if="exportDialogMode" class="settings-export-dialog-layer" @click="closeExportDialog()">
      <article class="settings-export-dialog" @click.stop>
        <header class="settings-export-dialog__header">
          <h3>{{ exportDialogMode === 'migration' ? '数据迁移备份' : '整理结果导出' }}</h3>
          <button
            type="button"
            class="settings-export-dialog__close"
            title="关闭弹窗"
            aria-label="关闭弹窗"
            @click="closeExportDialog()"
          >
            <Close theme="outline" :size="18" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
          </button>
        </header>

        <div v-if="exportDialogMode === 'migration'" class="settings-export-dialog__body">
          <p class="settings-export-dialog__lead">
            用于换电脑、重装系统或迁移绿色版目录后继续使用 illuTag。该备份只导出软件配置和索引，不导出原图。
          </p>
          <section class="settings-export-dialog__section">
            <h4>导出内容</h4>
            <p>
              图库路径、图片索引、用户文件夹树、图片-文件夹关系、收藏/回收站状态、自定义标签、标签管理、文件夹规则、参考板、画师识别与设置。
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
              <Upload theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
              <span>导入备份</span>
            </button>
            <button class="primary-button" type="button" @click="handlers.exportMigrationBackup()">
              <Download theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
              <span>导出备份</span>
            </button>
          </div>
        </div>

        <div v-else class="settings-export-dialog__body">
          <p class="settings-export-dialog__lead">
            用于不继续使用 illuTag 时，导出一份普通文件夹结构，方便在系统文件管理器或其他软件中继续整理。
          </p>
          <div class="settings-export-dialog__scope-switch">
            <div class="settings__segmented-control" role="group" aria-label="导出范围">
              <button
                type="button"
                :class="{ 'is-active': organizedExportScope === 'all' }"
                :aria-pressed="organizedExportScope === 'all'"
                @click="organizedExportScope = 'all'"
              >
                全部文件夹
              </button>
              <button
                type="button"
                :class="{ 'is-active': organizedExportScope === 'selected' }"
                :aria-pressed="organizedExportScope === 'selected'"
                @click="organizedExportScope = 'selected'"
              >
                指定文件夹
              </button>
            </div>
          </div>
          <div v-if="organizedExportScope === 'selected'" class="settings-export-dialog__folder-picker">
            <p class="settings-export-dialog__folder-picker-hint">
              选择父文件夹会包含其子文件夹；取消部分子文件夹后，父文件夹会显示半选状态。
            </p>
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
              <FolderOpen theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
              <span>选择导出目录</span>
            </button>
          </div>
        </div>
      </article>
    </div>
  </div>
</template>

<style scoped>
.gpu-download-progress {
  width: min(260px, 100%);
}
</style>
