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
  updateScrollTop: [scrollTop: number]
  updateSearchQuery: [query: string]
  updateSort: [sort: ArtistSort]
  updateTab: [tab: ArtistTab]
}>()

const AVATAR_PALETTE = ['#2b6f5a', '#3b6ea5', '#7c5cbf', '#b36b43', '#3d8380']

const activeTab = ref<ArtistTab>(props.initialTab)
const searchQuery = ref(props.initialSearchQuery)
const sortBy = ref<ArtistSort>(props.initialSort)
const failedCoverIds = ref<Record<number, boolean>>({})
const failedAvatarIds = ref<Record<number, boolean>>({})

const sortFavoriteIdsSnapshot = ref<Set<number>>(new Set())
let snapshotCaptured = false
let scrollRestoredThisMount = false

const scrollEl = ref<HTMLElement | null>(null)
const trackEl = ref<HTMLElement | null>(null)
const scrollbarVisible = ref(false)
const thumbHeight = ref(32)
const thumbTop = ref(0)
let scrollResizeObserver: ResizeObserver | null = null
let draggingThumb = false
let dragStartY = 0
let dragStartScrollTop = 0

function captureFavoriteSnapshot() {
  sortFavoriteIdsSnapshot.value = new Set(
    props.items.filter((item) => Boolean(item.account.isFavorite)).map((item) => item.account.id),
  )
  snapshotCaptured = props.items.length > 0
}

function syncCustomScrollbar() {
  const el = scrollEl.value
  if (!el) return
  const { scrollHeight, clientHeight, scrollTop } = el
  const maxScroll = scrollHeight - clientHeight
  if (maxScroll <= 1 || clientHeight <= 0) {
    scrollbarVisible.value = false
    thumbTop.value = 0
    return
  }
  scrollbarVisible.value = true
  const trackHeight = trackEl.value?.clientHeight || Math.max(0, clientHeight - 32)
  const ratio = clientHeight / scrollHeight
  const height = Math.max(28, Math.round(trackHeight * ratio))
  const maxThumbTop = Math.max(0, trackHeight - height)
  thumbHeight.value = height
  thumbTop.value = maxScroll > 0 ? Math.round((scrollTop / maxScroll) * maxThumbTop) : 0
}

async function restoreSavedScroll() {
  if (scrollRestoredThisMount || props.items.length === 0) return
  scrollRestoredThisMount = true
  await nextTick()
  const el = scrollEl.value
  if (!el) return
  if (props.savedScrollTop > 0) {
    el.scrollTop = props.savedScrollTop
  }
  syncCustomScrollbar()
  requestAnimationFrame(() => {
    const currentEl = scrollEl.value
    if (!currentEl) return
    if (props.savedScrollTop > 0) {
      currentEl.scrollTop = props.savedScrollTop
    }
    syncCustomScrollbar()
  })
}

function onScroll() {
  const el = scrollEl.value
  if (!el) return
  emit('updateScrollTop', el.scrollTop)
  syncCustomScrollbar()
}

function onThumbPointerDown(event: PointerEvent) {
  const el = scrollEl.value
  if (!el || event.button !== 0) return
  event.preventDefault()
  event.stopPropagation()
  draggingThumb = true
  dragStartY = event.clientY
  dragStartScrollTop = el.scrollTop
  window.addEventListener('pointermove', onThumbPointerMove)
  window.addEventListener('pointerup', onThumbPointerUp)
}

function onThumbPointerMove(event: PointerEvent) {
  const el = scrollEl.value
  const track = trackEl.value
  if (!draggingThumb || !el || !track) return
  const maxScroll = el.scrollHeight - el.clientHeight
  const maxThumbTop = Math.max(1, track.clientHeight - thumbHeight.value)
  const deltaY = event.clientY - dragStartY
  el.scrollTop = Math.max(0, Math.min(maxScroll, dragStartScrollTop + (deltaY / maxThumbTop) * maxScroll))
}

function onThumbPointerUp() {
  if (!draggingThumb) return
  draggingThumb = false
  window.removeEventListener('pointermove', onThumbPointerMove)
  window.removeEventListener('pointerup', onThumbPointerUp)
}

function onTrackPointerDown(event: PointerEvent) {
  const el = scrollEl.value
  const track = trackEl.value
  if (!el || !track || event.button !== 0) return
  if ((event.target as HTMLElement | null)?.closest('.artists-scrollbar__thumb')) return
  const rect = track.getBoundingClientRect()
  const clickY = event.clientY - rect.top - thumbHeight.value / 2
  const maxThumbTop = Math.max(1, rect.height - thumbHeight.value)
  const ratio = Math.max(0, Math.min(1, clickY / maxThumbTop))
  el.scrollTop = ratio * (el.scrollHeight - el.clientHeight)
}

function setTab(next: ArtistTab) {
  if (activeTab.value === next) return
  activeTab.value = next
  captureFavoriteSnapshot()
  emit('updateTab', next)
  if (scrollEl.value) {
    scrollEl.value.scrollTop = 0
    emit('updateScrollTop', 0)
  }
  void nextTick().then(syncCustomScrollbar)
}

function setSort(next: ArtistSort) {
  sortBy.value = next
  captureFavoriteSnapshot()
  emit('updateSort', next)
  void nextTick().then(syncCustomScrollbar)
}

watch(searchQuery, (next) => {
  emit('updateSearchQuery', next)
  void nextTick().then(syncCustomScrollbar)
})

watch(
  () => props.initialTab,
  (next) => {
    activeTab.value = next
  },
)

watch(
  () => props.items,
  (nextItems, prevItems) => {
    if (!snapshotCaptured && nextItems.length > 0) {
      captureFavoriteSnapshot()
    }
    if (!prevItems || prevItems.length !== nextItems.length) {
      failedCoverIds.value = {}
      failedAvatarIds.value = {}
    }
    void restoreSavedScroll()
    void nextTick().then(syncCustomScrollbar)
  },
  { immediate: true },
)

onMounted(async () => {
  if (props.items.length > 0 && !snapshotCaptured) {
    captureFavoriteSnapshot()
  }
  if (scrollEl.value && typeof ResizeObserver !== 'undefined') {
    scrollResizeObserver = new ResizeObserver(() => {
      syncCustomScrollbar()
    })
    scrollResizeObserver.observe(scrollEl.value)
  }
  window.addEventListener('resize', syncCustomScrollbar, { passive: true })
  await restoreSavedScroll()
  syncCustomScrollbar()
})

onBeforeUnmount(() => {
  scrollResizeObserver?.disconnect()
  scrollResizeObserver = null
  window.removeEventListener('resize', syncCustomScrollbar)
  onThumbPointerUp()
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
  if (failedCoverIds.value[item.account.id]) return null
  const raw = item.coverThumbnailPath || item.coverImagePath
  return raw ? convertFileSrc(raw) : null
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

    <div class="artists-view__body">
      <div ref="scrollEl" class="artists-view__scroll" @scroll="onScroll">
        <div v-if="loading && items.length === 0" class="artists-view__empty">
          <Peoples theme="outline" :size="32" :stroke-width="2" :fill="['currentColor']" aria-hidden="true" />
          <p class="artists-view__empty-title">正在读取画师列表…</p>
        </div>

        <div v-else-if="filteredItems.length > 0" class="artists-grid">
          <article
            v-for="item in filteredItems"
            :key="item.account.id"
            class="artist-dir-card"
            @click="emit('selectArtist', item.account)"
          >
            <div class="artist-dir-card__cover">
              <img
                v-if="coverSrcFor(item)"
                :src="coverSrcFor(item)!"
                alt=""
                loading="lazy"
                draggable="false"
                @error="failedCoverIds[item.account.id] = true"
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

      <div
        v-show="scrollbarVisible"
        class="artists-scrollbar"
        aria-hidden="true"
        @pointerdown="onTrackPointerDown"
      >
        <div ref="trackEl" class="artists-scrollbar__track">
          <div
            class="artists-scrollbar__thumb"
            :style="{ height: `${thumbHeight}px`, transform: `translateY(${thumbTop}px)` }"
            @pointerdown="onThumbPointerDown"
          />
        </div>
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
  padding: 20px var(--gallery-edge-safe-area, 28px) 16px;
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

.artists-view__body {
  position: relative;
  flex: 1;
  min-height: 0;
  display: flex;
}

.artists-view__scroll {
  flex: 1;
  min-width: 0;
  min-height: 0;
  overflow-y: auto;
  overflow-x: hidden;
  padding: 18px var(--gallery-edge-safe-area, 28px) 48px;
  background: var(--illu-surface-2);
  scrollbar-width: none;
  -ms-overflow-style: none;
}

.artists-view__scroll::-webkit-scrollbar {
  width: 0;
  height: 0;
}

.artists-scrollbar {
  position: absolute;
  z-index: 8;
  top: 16px;
  right: 8px;
  bottom: 16px;
  width: 14px;
  padding: 0 4px;
  pointer-events: auto;
  touch-action: none;
}

.artists-scrollbar__track {
  position: relative;
  width: 100%;
  height: 100%;
  border-radius: 999px;
  background: rgb(151 166 183 / 0.18);
}

.artists-scrollbar__thumb {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
  min-height: 28px;
  border-radius: 999px;
  background: #82d5b8;
  cursor: grab;
  touch-action: none;
}

.artists-scrollbar__thumb:active {
  cursor: grabbing;
}

.artists-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(clamp(200px, 15.5vw, 250px), 1fr));
  gap: 16px;
}

.artist-dir-card {
  display: flex;
  flex-direction: column;
  border: 1px solid var(--illu-border-soft);
  border-radius: 14px;
  background: var(--illu-surface);
  overflow: hidden;
  cursor: pointer;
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
  aspect-ratio: 4 / 3;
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
  background: rgba(12, 17, 24, 0.64);
  backdrop-filter: blur(6px);
  color: #ffffff;
  font-size: 11.5px;
  font-weight: 600;
}

.artist-dir-card__footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 11px 12px;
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
