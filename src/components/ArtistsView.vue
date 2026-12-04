<script setup lang="ts">
import { convertFileSrc } from '@tauri-apps/api/core'
import CloseSmall from '@icon-park/vue-next/es/icons/CloseSmall'
import Peoples from '@icon-park/vue-next/es/icons/Peoples'
import Search from '@icon-park/vue-next/es/icons/Search'
import SettingTwo from '@icon-park/vue-next/es/icons/SettingTwo'
import Star from '@icon-park/vue-next/es/icons/Star'
import WaterfallsV from '@icon-park/vue-next/es/icons/WaterfallsV'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { artistName, type ArtistAccount, type ArtistDirectoryItem } from '../types/artists'

type ArtistTab = 'all' | 'favorites'
type ArtistSort = 'fav_first' | 'count_desc' | 'name_asc'

const props = withDefaults(
  defineProps<{
    items: ArtistDirectoryItem[]
    loading: boolean
    recognitionEnabled: boolean
    initialTab?: ArtistTab
    initialSearchQuery?: string
    initialSort?: ArtistSort
    savedScrollTop?: number
  }>(),
  {
    initialTab: 'all',
    initialSearchQuery: '',
    initialSort: 'fav_first',
    savedScrollTop: 0,
  },
)

const emit = defineEmits<{
  selectArtist: [account: ArtistAccount]
  toggleFavorite: [account: ArtistAccount]
  openFavoriteArtistsFeed: []
  openArtistSettings: []
  setScrollElement: [el: HTMLElement | null]
  scrollMetricsChange: []
  updateScrollTop: [scrollTop: number]
  updateSearchQuery: [query: string]
  updateSort: [sort: ArtistSort]
  updateTab: [tab: ArtistTab]
}>()

const AVATAR_PALETTE = ['#2b6f5a', '#3b6ea5', '#7c5cbf', '#b36b43', '#3d8380']
const GRID_GAP = 16
const SCROLL_TOP_PADDING = 18
const CARD_FOOTER_HEIGHT = 58
const CARD_BORDER_TOTAL = 2
const OVERSCAN_ROWS_ABOVE = 2
const OVERSCAN_ROWS_BELOW = 3

const activeTab = ref<ArtistTab>(props.initialTab)
const searchQuery = ref(props.initialSearchQuery)
const sortBy = ref<ArtistSort>(props.initialSort)
const failedThumbIds = ref<Record<number, boolean>>({})
const failedCoverIds = ref<Record<number, boolean>>({})
const failedAvatarIds = ref<Record<number, boolean>>({})

const sortFavoriteIdsSnapshot = ref<Set<number>>(new Set())
let snapshotCaptured = false
let scrollRestoredThisMount = false
let isRestoringScroll = props.savedScrollTop > 0
let unmounted = false

const scrollEl = ref<HTMLElement | null>(null)
const gridShellEl = ref<HTMLElement | null>(null)
const viewportHeight = ref(720)
const gridWidth = ref(960)
const viewportScrollTop = ref(Math.max(0, props.savedScrollTop))

let scrollResizeObserver: ResizeObserver | null = null
let gridResizeObserver: ResizeObserver | null = null

function captureFavoriteSnapshot() {
  sortFavoriteIdsSnapshot.value = new Set(
    props.items.filter((item) => Boolean(item.account.isFavorite)).map((item) => item.account.id),
  )
  snapshotCaptured = props.items.length > 0
}

function measureContainers() {
  if (scrollEl.value) {
    viewportHeight.value = Math.max(240, scrollEl.value.clientHeight)
  }
  if (gridShellEl.value) {
    const measured = gridShellEl.value.clientWidth
    if (measured > 0) {
      gridWidth.value = measured
    }
  }
}

function notifyMetricsChange() {
  void nextTick().then(() => {
    measureContainers()
    emit('scrollMetricsChange')
  })
}

async function restoreSavedScroll() {
  if (scrollRestoredThisMount || !scrollEl.value || props.items.length === 0) return
  scrollRestoredThisMount = true
  const targetTop = props.savedScrollTop
  viewportScrollTop.value = Math.max(0, targetTop)
  if (targetTop <= 0) {
    isRestoringScroll = false
    notifyMetricsChange()
    return
  }
  isRestoringScroll = true
  await nextTick()
  if (unmounted || !scrollEl.value) return
  measureContainers()
  scrollEl.value.scrollTop = targetTop
  emit('scrollMetricsChange')
  requestAnimationFrame(() => {
    if (unmounted) return
    if (scrollEl.value) {
      scrollEl.value.scrollTop = targetTop
      viewportScrollTop.value = scrollEl.value.scrollTop
    }
    isRestoringScroll = false
    emit('scrollMetricsChange')
  })
}

function onScroll() {
  const el = scrollEl.value
  if (!el) return
  viewportScrollTop.value = el.scrollTop
  if (!isRestoringScroll) {
    emit('updateScrollTop', el.scrollTop)
  }
  emit('scrollMetricsChange')
}

function setTab(next: ArtistTab) {
  if (activeTab.value === next) return
  activeTab.value = next
  captureFavoriteSnapshot()
  emit('updateTab', next)
  viewportScrollTop.value = 0
  if (scrollEl.value) {
    scrollEl.value.scrollTop = 0
    emit('updateScrollTop', 0)
  }
  notifyMetricsChange()
}

function setSort(next: ArtistSort) {
  sortBy.value = next
  captureFavoriteSnapshot()
  emit('updateSort', next)
  notifyMetricsChange()
}

watch(searchQuery, (next) => {
  emit('updateSearchQuery', next)
  viewportScrollTop.value = 0
  if (scrollEl.value) {
    scrollEl.value.scrollTop = 0
    emit('updateScrollTop', 0)
  }
  notifyMetricsChange()
})

watch(
  () => props.initialTab,
  (next) => {
    activeTab.value = next
  },
)

watch(gridShellEl, (el) => {
  gridResizeObserver?.disconnect()
  gridResizeObserver = null
  if (!el) return
  measureContainers()
  if (typeof ResizeObserver !== 'undefined') {
    gridResizeObserver = new ResizeObserver(() => {
      measureContainers()
      emit('scrollMetricsChange')
    })
    gridResizeObserver.observe(el)
  }
})

watch(
  () => props.items,
  (nextItems, prevItems) => {
    if (!snapshotCaptured && nextItems.length > 0) {
      captureFavoriteSnapshot()
    }
    if (!prevItems || prevItems.length !== nextItems.length) {
      failedThumbIds.value = {}
      failedCoverIds.value = {}
      failedAvatarIds.value = {}
    }
    if (scrollEl.value && !scrollRestoredThisMount && nextItems.length > 0) {
      void restoreSavedScroll()
    } else {
      notifyMetricsChange()
    }
  },
)

onMounted(async () => {
  if (props.items.length > 0 && !snapshotCaptured) {
    captureFavoriteSnapshot()
  }
  emit('setScrollElement', scrollEl.value)
  measureContainers()
  if (scrollEl.value && typeof ResizeObserver !== 'undefined') {
    scrollResizeObserver = new ResizeObserver(() => {
      measureContainers()
      emit('scrollMetricsChange')
    })
    scrollResizeObserver.observe(scrollEl.value)
  }
  if (props.items.length > 0) {
    await restoreSavedScroll()
  } else {
    isRestoringScroll = false
    notifyMetricsChange()
  }
})

onBeforeUnmount(() => {
  unmounted = true
  if (!isRestoringScroll && scrollEl.value) {
    emit('updateScrollTop', scrollEl.value.scrollTop)
  }
  scrollResizeObserver?.disconnect()
  scrollResizeObserver = null
  gridResizeObserver?.disconnect()
  gridResizeObserver = null
  emit('setScrollElement', null)
})

const favoritedItems = computed(() => props.items.filter((item) => Boolean(item.account.isFavorite)))
const favoritedWorksCount = computed(() =>
  favoritedItems.value.reduce((sum, item) => sum + item.imageCount, 0),
)

const filteredItems = computed(() => {
  const query = searchQuery.value.trim().toLowerCase()
  const base = activeTab.value === 'favorites' ? favoritedItems.value : props.items
  const matched = query
    ? base.filter((item) => {
        const account = item.account
        const fields = [
          account.nickname,
          account.remoteName,
          account.handle,
          `@${account.handle}`,
        ]
        return fields.some((field) => Boolean(field && field.toLowerCase().includes(query)))
      })
    : [...base]

  matched.sort((a, b) => {
    if (sortBy.value === 'fav_first') {
      const aFav = sortFavoriteIdsSnapshot.value.has(a.account.id)
      const bFav = sortFavoriteIdsSnapshot.value.has(b.account.id)
      if (aFav !== bFav) return aFav ? -1 : 1
      if (b.imageCount !== a.imageCount) return b.imageCount - a.imageCount
    } else if (sortBy.value === 'count_desc') {
      if (b.imageCount !== a.imageCount) return b.imageCount - a.imageCount
    }
    return artistName(a.account).localeCompare(artistName(b.account), 'zh-CN')
  })

  return matched
})

const gridMetrics = computed(() => {
  const width = Math.max(220, gridWidth.value)
  const minCardWidth = Math.max(200, Math.min(250, Math.round(width * 0.165)))
  const columnCount = Math.max(1, Math.floor((width + GRID_GAP) / (minCardWidth + GRID_GAP)))
  const cardWidth = (width - GRID_GAP * (columnCount - 1)) / columnCount
  const coverHeight = Math.max(120, Math.round(cardWidth * 0.75))
  const cardHeight = coverHeight + CARD_FOOTER_HEIGHT + CARD_BORDER_TOTAL
  const rowStride = cardHeight + GRID_GAP
  return { columnCount, coverHeight, cardHeight, rowStride }
})

const totalRows = computed(() =>
  Math.ceil(filteredItems.value.length / gridMetrics.value.columnCount),
)

const totalGridHeight = computed(() =>
  totalRows.value > 0 ? totalRows.value * gridMetrics.value.rowStride - GRID_GAP : 0,
)

const visibleRowRange = computed(() => {
  const rows = totalRows.value
  if (rows === 0) return { startRow: 0, endRow: 0 }
  const stride = gridMetrics.value.rowStride
  const top = Math.max(0, viewportScrollTop.value - SCROLL_TOP_PADDING)
  const height = Math.max(360, viewportHeight.value)
  const startRow = Math.max(0, Math.floor(top / stride) - OVERSCAN_ROWS_ABOVE)
  const endRow = Math.min(rows, Math.ceil((top + height) / stride) + OVERSCAN_ROWS_BELOW)
  return { startRow, endRow }
})

const visibleGridItems = computed(() => {
  const { columnCount } = gridMetrics.value
  const { startRow, endRow } = visibleRowRange.value
  return filteredItems.value.slice(startRow * columnCount, endRow * columnCount)
})

const visibleGridStyle = computed(() => ({
  transform: `translateY(${visibleRowRange.value.startRow * gridMetrics.value.rowStride}px)`,
  gridTemplateColumns: `repeat(${gridMetrics.value.columnCount}, minmax(0, 1fr))`,
}))

function badgeColorFor(handle: string) {
  let hash = 0
  for (let i = 0; i < handle.length; i += 1) {
    hash = (hash * 31 + handle.charCodeAt(i)) % AVATAR_PALETTE.length
  }
  return AVATAR_PALETTE[Math.abs(hash) % AVATAR_PALETTE.length]
}

function initialFor(account: ArtistAccount) {
  const label = account.nickname?.trim() || account.remoteName?.trim() || account.handle
  return label.slice(0, 1).toUpperCase()
}

function coverSrcFor(item: ArtistDirectoryItem) {
  const id = item.account.id
  if (failedCoverIds.value[id]) return null
  if (!failedThumbIds.value[id] && item.coverThumbnailPath) {
    return convertFileSrc(item.coverThumbnailPath)
  }
  return item.coverImagePath ? convertFileSrc(item.coverImagePath) : null
}

function onCoverError(item: ArtistDirectoryItem) {
  const id = item.account.id
  if (!failedThumbIds.value[id] && item.coverThumbnailPath && item.coverImagePath) {
    failedThumbIds.value[id] = true
    return
  }
  failedCoverIds.value[id] = true
}

function avatarSrcFor(account: ArtistAccount) {
  if (failedAvatarIds.value[account.id] || !account.avatarPath) return null
  return `${convertFileSrc(account.avatarPath)}?v=${account.profileSyncedAt ?? 0}`
}

function secondarySubtitle(account: ArtistAccount) {
  const parts = [`@${account.handle}`]
  if (account.nickname?.trim() && account.remoteName?.trim() && account.nickname.trim() !== account.remoteName.trim()) {
    parts.push(account.remoteName.trim())
  }
  return parts.join(' · ')
}
</script>

<template>
  <section class="artists-view">
    <header class="artists-view__header">
      <div class="artists-view__header-top">
        <div class="artists-view__title-group">
          <h1 class="artists-view__title">{{ activeTab === 'favorites' ? '收藏画师' : '画师列表' }}</h1>
          <span class="artists-view__stat">共 {{ filteredItems.length }} 位</span>
        </div>
        <button
          type="button"
          class="artists-view__feed-btn"
          :disabled="favoritedItems.length === 0"
          @click="emit('openFavoriteArtistsFeed')"
        >
          <WaterfallsV theme="outline" :size="15" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
          <span>浏览收藏画师全部作品（{{ favoritedWorksCount }} 张）</span>
        </button>
      </div>

      <div class="artists-view__toolbar">
        <div class="artists-view__filters">
          <div class="artists-view__seg">
            <button
              type="button"
              :class="{ 'is-active': activeTab === 'all' }"
              @click="setTab('all')"
            >
              全部画师 ({{ items.length }})
            </button>
            <button
              type="button"
              :class="{ 'is-active': activeTab === 'favorites' }"
              @click="setTab('favorites')"
            >
              已收藏 ({{ favoritedItems.length }})
            </button>
          </div>

          <div class="artists-view__search">
            <Search
              class="artists-view__search-icon"
              theme="outline"
              :size="15"
              :stroke-width="3"
              :fill="['currentColor']"
              aria-hidden="true"
            />
            <input
              v-model="searchQuery"
              type="text"
              class="artists-view__search-input"
              placeholder="搜索画师昵称、备注或 @id..."
            />
            <button
              v-if="searchQuery"
              type="button"
              class="artists-view__search-clear"
              aria-label="清空搜索"
              @click="searchQuery = ''"
            >
              <CloseSmall theme="outline" :size="14" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
            </button>
          </div>
        </div>

        <select
          :value="sortBy"
          class="artists-view__sort"
          aria-label="排序方式"
          @change="setSort(($event.target as HTMLSelectElement).value as ArtistSort)"
        >
          <option value="fav_first">收藏优先</option>
          <option value="count_desc">作品数最多</option>
          <option value="name_asc">名称 A-Z</option>
        </select>
      </div>
    </header>

    <div ref="scrollEl" class="artists-view__scroll" @scroll="onScroll">
      <div v-if="loading && items.length === 0" class="artists-view__empty">
        <Peoples theme="outline" :size="32" :stroke-width="2" :fill="['currentColor']" aria-hidden="true" />
        <p class="artists-view__empty-title">正在读取画师列表…</p>
      </div>

      <div
        v-else-if="filteredItems.length > 0"
        ref="gridShellEl"
        class="artists-grid-shell"
        :style="{ height: `${totalGridHeight}px` }"
      >
        <div class="artists-grid" :style="visibleGridStyle">
          <article
            v-for="item in visibleGridItems"
            :key="item.account.id"
            class="artist-dir-card"
            :style="{ height: `${gridMetrics.cardHeight}px` }"
            @click="emit('selectArtist', item.account)"
          >
            <div class="artist-dir-card__cover" :style="{ height: `${gridMetrics.coverHeight}px` }">
              <img
                v-if="coverSrcFor(item)"
                :src="coverSrcFor(item)!"
                alt=""
                loading="lazy"
                decoding="async"
                draggable="false"
                @error="onCoverError(item)"
              />
              <div
                v-else
                class="artist-dir-card__cover-fallback"
                :style="{ background: badgeColorFor(item.account.handle) }"
              >
                <span>{{ initialFor(item.account) }}</span>
              </div>
              <span class="artist-dir-card__count">{{ item.imageCount }} 张</span>
            </div>

            <div class="artist-dir-card__footer">
              <div class="artist-dir-card__identity">
                <div
                  class="artist-dir-card__avatar"
                  :class="{ 'has-image': Boolean(avatarSrcFor(item.account)) }"
                  :style="avatarSrcFor(item.account) ? undefined : { background: badgeColorFor(item.account.handle) }"
                >
                  <img
                    v-if="avatarSrcFor(item.account)"
                    :src="avatarSrcFor(item.account)!"
                    alt=""
                    loading="lazy"
                    decoding="async"
                    draggable="false"
                    @error="failedAvatarIds[item.account.id] = true"
                  />
                  <template v-else>{{ initialFor(item.account) }}</template>
                </div>
                <div class="artist-dir-card__names">
                  <div class="artist-dir-card__name" :title="artistName(item.account)">
                    {{ artistName(item.account) }}
                  </div>
                  <div class="artist-dir-card__handle" :title="secondarySubtitle(item.account)">
                    {{ secondarySubtitle(item.account) }}
                  </div>
                </div>
              </div>

              <button
                type="button"
                class="artist-dir-card__fav"
                :class="{ 'is-fav': item.account.isFavorite }"
                :title="item.account.isFavorite ? '取消收藏画师' : '收藏画师'"
                :aria-label="item.account.isFavorite ? '取消收藏画师' : '收藏画师'"
                @click.stop="emit('toggleFavorite', item.account)"
              >
                <Star
                  :theme="item.account.isFavorite ? 'filled' : 'outline'"
                  :size="17"
                  :stroke-width="3"
                  :fill="['currentColor']"
                  aria-hidden="true"
                />
              </button>
            </div>
          </article>
        </div>
      </div>

      <div v-else class="artists-view__empty">
        <Search theme="outline" :size="32" :stroke-width="2" :fill="['currentColor']" aria-hidden="true" />
        <p class="artists-view__empty-title">
          {{
            searchQuery.trim()
              ? '没有找到匹配的画师'
              : activeTab === 'favorites'
                ? '还没有收藏画师'
                : recognitionEnabled
                  ? '还没有识别到的画师'
                  : '还没有开启画师识别'
          }}
        </p>
        <p class="artists-view__empty-sub">
          {{
            searchQuery.trim()
              ? '支持模糊匹配备注、昵称或 @id，换个关键词试试'
              : activeTab === 'favorites'
                ? '在画师卡片右下角或图片详情页点亮星标即可收藏'
                : recognitionEnabled
                  ? '在设置里配置文件名规则或手动识别画师后，这里会展示画师卡片'
                  : '先到设置里开启画师识别并扫描一次，就能自动生成画师图鉴'
          }}
        </p>
        <button
          v-if="!recognitionEnabled && items.length === 0 && !searchQuery.trim()"
          type="button"
          class="artists-view__settings-btn"
          @click="emit('openArtistSettings')"
        >
          <SettingTwo theme="outline" :size="15" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
          <span>前往画师识别设置</span>
        </button>
      </div>
    </div>
  </section>
</template>

<style scoped>
.artists-view {
  display: flex;
  flex-direction: column;
  flex: 1;
  width: 100%;
  min-width: 0;
  height: 100%;
  min-height: 0;
  background: var(--illu-surface);
}

.artists-view__header {
  display: flex;
  flex-direction: column;
  gap: 14px;
  padding: 20px var(--gallery-edge-safe-area, 42px) 16px;
  border-bottom: 1px solid var(--illu-border-soft);
  background: var(--illu-surface);
}

.artists-view__header-top {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.artists-view__title-group {
  display: flex;
  align-items: center;
  gap: 10px;
}

.artists-view__title {
  margin: 0;
  color: var(--illu-text);
  font-size: 20px;
  font-weight: 700;
}

.artists-view__stat {
  padding: 3px 10px;
  border: 1px solid var(--illu-border-soft);
  border-radius: 999px;
  background: var(--illu-surface-2);
  color: var(--illu-text-2);
  font-size: 12px;
  font-weight: 500;
}

.artists-view__feed-btn {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  height: 36px;
  padding: 0 14px;
  border: 1px solid var(--illu-accent-border);
  border-radius: 10px;
  background: var(--illu-accent-soft);
  color: var(--illu-accent-text);
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
  transition: background-color 140ms ease, border-color 140ms ease, color 140ms ease;
}

.artists-view__feed-btn:hover:not(:disabled) {
  border-color: var(--illu-primary);
  background: var(--illu-primary);
  color: #ffffff;
}

.artists-view__feed-btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.artists-view__toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.artists-view__filters {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px;
  flex: 1;
  min-width: 260px;
}

.artists-view__seg {
  display: inline-flex;
  gap: 2px;
  padding: 3px;
  border: 1px solid var(--illu-border-soft);
  border-radius: 10px;
  background: var(--illu-seg-track);
}

.artists-view__seg button {
  height: 30px;
  padding: 0 12px;
  border: 0;
  border-radius: 7px;
  background: transparent;
  color: var(--illu-text-2);
  font-size: 12.5px;
  font-weight: 500;
  cursor: pointer;
  transition: background-color 140ms ease, color 140ms ease, box-shadow 140ms ease;
}

.artists-view__seg button.is-active {
  background: var(--illu-seg-thumb);
  color: var(--illu-text);
  font-weight: 600;
  box-shadow: var(--illu-seg-shadow);
}

.artists-view__search {
  position: relative;
  display: flex;
  align-items: center;
  flex: 1;
  min-width: 220px;
  max-width: 440px;
  height: 38px;
  padding: 0 34px 0 36px;
  border: 1px solid var(--illu-border);
  border-radius: 10px;
  background: var(--illu-input-bg);
  transition: border-color 140ms ease, box-shadow 140ms ease;
}

.artists-view__search:focus-within {
  border-color: var(--illu-accent);
  box-shadow: 0 0 0 3px var(--illu-primary-ring);
}

.artists-view__search-icon {
  position: absolute;
  left: 12px;
  color: var(--illu-text-muted);
  pointer-events: none;
}

.artists-view__search-input {
  width: 100%;
  min-width: 0;
  border: 0;
  background: transparent;
  color: var(--illu-text);
  font-size: 13.5px;
  outline: none;
}

.artists-view__search-input::placeholder {
  color: var(--illu-text-muted);
}

.artists-view__search-clear {
  position: absolute;
  right: 8px;
  width: 22px;
  height: 22px;
  display: grid;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 999px;
  background: transparent;
  color: var(--illu-text-muted);
  cursor: pointer;
}

.artists-view__search-clear:hover {
  background: var(--illu-surface-3);
  color: var(--illu-text);
}

.artists-view__sort {
  height: 38px;
  padding: 0 12px;
  border: 1px solid var(--illu-border);
  border-radius: 10px;
  background: var(--illu-input-bg);
  color: var(--illu-text);
  font-size: 13px;
  outline: none;
  cursor: pointer;
}

.artists-view__scroll {
  flex: 1;
  min-width: 0;
  min-height: 0;
  overflow-y: auto;
  overflow-x: hidden;
  padding: 18px var(--gallery-edge-safe-area, 42px) 48px;
  background: var(--illu-surface-2);
  scrollbar-width: none;
  -ms-overflow-style: none;
}

.artists-view__scroll::-webkit-scrollbar {
  width: 0;
  height: 0;
}

.artists-grid-shell {
  position: relative;
  width: 100%;
}

.artists-grid {
  display: grid;
  gap: 16px;
  will-change: transform;
}

.artist-dir-card {
  display: flex;
  flex-direction: column;
  box-sizing: border-box;
  border: 1px solid var(--illu-border-soft);
  border-radius: 14px;
  background: var(--illu-surface);
  overflow: hidden;
  cursor: pointer;
  contain: layout style paint;
  transition: transform 160ms ease, border-color 160ms ease, box-shadow 160ms ease;
}

.artist-dir-card:hover {
  transform: translateY(-2px);
  border-color: var(--illu-accent-border);
  box-shadow: var(--illu-menu-shadow);
}

.artist-dir-card__cover {
  position: relative;
  width: 100%;
  flex-shrink: 0;
  overflow: hidden;
  background: var(--illu-surface-3);
}

.artist-dir-card__cover img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
  transition: transform 240ms ease;
}

.artist-dir-card:hover .artist-dir-card__cover img {
  transform: scale(1.04);
}

.artist-dir-card__cover-fallback {
  width: 100%;
  height: 100%;
  display: grid;
  place-items: center;
  color: #ffffff;
  font-size: 36px;
  font-weight: 700;
  opacity: 0.85;
}

.artist-dir-card__count {
  position: absolute;
  top: 10px;
  right: 10px;
  padding: 3px 9px;
  border-radius: 999px;
  background: rgba(12, 17, 24, 0.76);
  color: #ffffff;
  font-size: 11.5px;
  font-weight: 600;
}

.artist-dir-card__footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  height: 58px;
  flex-shrink: 0;
  box-sizing: border-box;
  padding: 0 12px;
  border-top: 1px solid var(--illu-border-soft);
  background: var(--illu-surface);
}

.artist-dir-card__identity {
  display: flex;
  align-items: center;
  gap: 9px;
  min-width: 0;
  flex: 1;
}

.artist-dir-card__avatar {
  flex: 0 0 auto;
  width: 34px;
  height: 34px;
  border-radius: 50%;
  display: grid;
  place-items: center;
  overflow: hidden;
  color: #ffffff;
  font-size: 13px;
  font-weight: 700;
}

.artist-dir-card__avatar.has-image {
  background: transparent;
}

.artist-dir-card__avatar img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}

.artist-dir-card__names {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 1px;
}

.artist-dir-card__name {
  color: var(--illu-text);
  font-size: 13.5px;
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.artist-dir-card__handle {
  color: var(--illu-text-muted);
  font-size: 11.5px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.artist-dir-card__fav {
  flex: 0 0 auto;
  width: 32px;
  height: 32px;
  display: grid;
  place-items: center;
  padding: 0;
  border: 1px solid transparent;
  border-radius: 9px;
  background: transparent;
  color: var(--illu-text-muted);
  cursor: pointer;
  transition: background-color 140ms ease, color 140ms ease, border-color 140ms ease, transform 120ms ease;
}

.artist-dir-card__fav:hover {
  background: var(--illu-fav-soft);
  color: var(--illu-fav);
}

.artist-dir-card__fav.is-fav {
  border-color: var(--illu-fav-border);
  background: var(--illu-fav-soft);
  color: var(--illu-fav);
}

.artist-dir-card__fav:active {
  transform: scale(0.92);
}

.artists-view__empty {
  height: 100%;
  min-height: 280px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  padding: 24px;
  text-align: center;
  color: var(--illu-text-muted);
}

.artists-view__empty-title {
  margin: 4px 0 0;
  color: var(--illu-text-2);
  font-size: 15px;
  font-weight: 600;
}

.artists-view__empty-sub {
  margin: 0;
  max-width: 420px;
  color: var(--illu-text-muted);
  font-size: 13px;
  line-height: 1.5;
}

.artists-view__settings-btn {
  margin-top: 8px;
  display: inline-flex;
  align-items: center;
  gap: 7px;
  height: 36px;
  padding: 0 14px;
  border: 0;
  border-radius: 10px;
  background: var(--illu-primary);
  color: #ffffff;
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
}

.artists-view__settings-btn:hover {
  background: var(--illu-primary-hover);
}
</style>
