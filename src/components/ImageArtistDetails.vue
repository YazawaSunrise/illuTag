<script setup lang="ts">
import { convertFileSrc, invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import Close from '@icon-park/vue-next/es/icons/Close'
import Down from '@icon-park/vue-next/es/icons/Down'
import Edit from '@icon-park/vue-next/es/icons/Edit'
import Inbox from '@icon-park/vue-next/es/icons/Inbox'
import LinkOut from '@icon-park/vue-next/es/icons/LinkOut'
import Plus from '@icon-park/vue-next/es/icons/Plus'
import Refresh from '@icon-park/vue-next/es/icons/Refresh'
import Search from '@icon-park/vue-next/es/icons/Search'
import Star from '@icon-park/vue-next/es/icons/Star'
import Switch from '@icon-park/vue-next/es/icons/Switch'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import {
  artistName,
  type ArtistAccount,
  type ArtistConfig,
  type ArtistDetail,
  type MarkRepostResult,
  type RefreshArtistProfileResult,
} from '../types/artists'

const props = withDefaults(
  defineProps<{
    imageId: string
    autoSyncEnabled?: boolean
  }>(),
  {
    autoSyncEnabled: true,
  },
)
const emit = defineEmits<{
  browse: [account: ArtistAccount]
  changed: [account?: ArtistAccount]
  configUpdated: [config: ArtistConfig]
}>()

const AVATAR_PALETTE = ['#2b6f5a', '#3b6ea5', '#7c5cbf', '#b36b43', '#3d8380']

const detail = ref<ArtistDetail | null>(null)
const menu = ref(false)
const editor = ref<'artist' | 'nickname' | null>(null)
const draft = ref('')
const busy = ref(false)
const refreshing = ref(false)
const avatarLoadError = ref(false)
const error = ref('')
const input = ref<HTMLInputElement | null>(null)

let request = 0
let unlistenProfileUpdated: UnlistenFn | null = null

const separateSource = computed(() =>
  detail.value?.source && detail.value.source.id !== detail.value.artist?.id ? detail.value.source : null,
)

const avatarBadgeColor = computed(() => {
  const handle = detail.value?.artist?.handle ?? ''
  let h = 0
  for (let i = 0; i < handle.length; i += 1) {
    h = (h * 31 + handle.charCodeAt(i)) % AVATAR_PALETTE.length
  }
  return AVATAR_PALETTE[h]
})

const avatarInitial = computed(() => {
  const artist = detail.value?.artist
  if (!artist) return ''
  const label = artist.nickname?.trim() || artist.remoteName?.trim() || artist.handle
  return label.slice(0, 1).toUpperCase()
})

const avatarSrc = computed(() => {
  const artist = detail.value?.artist
  if (!artist?.avatarPath || avatarLoadError.value) return null
  return `${convertFileSrc(artist.avatarPath)}?v=${artist.profileSyncedAt ?? 0}`
})

const artistSubtitle = computed(() => {
  const artist = detail.value?.artist
  if (!artist) return ''
  const hasDisplayName = Boolean(artist.nickname?.trim() || artist.remoteName?.trim())
  const base = hasDisplayName ? `@${artist.handle}` : 'X 画师'
  if ((artist.profileSyncStatus ?? 'none') === 'none' && props.autoSyncEnabled) {
    return `${base} · 同步中…`
  }
  return base
})

onMounted(async () => {
  try {
    unlistenProfileUpdated = await listen<ArtistAccount>('artist-profile-updated', (event) => {
      const updated = event.payload
      if (!detail.value) return
      let changed = false
      let nextDetail = detail.value
      if (detail.value.artist?.id === updated.id) {
        avatarLoadError.value = false
        nextDetail = { ...nextDetail, artist: updated }
        changed = true
      }
      if (detail.value.source?.id === updated.id) {
        nextDetail = { ...nextDetail, source: updated }
      }
      detail.value = nextDetail
      if (changed) {
        emit('changed', updated)
      }
    })
  } catch {
    // Non-Tauri environment fallback
  }
})

onBeforeUnmount(() => {
  if (unlistenProfileUpdated) {
    unlistenProfileUpdated()
    unlistenProfileUpdated = null
  }
})

watch(
  () => props.imageId,
  async (id) => {
    const current = ++request
    detail.value = null
    menu.value = false
    editor.value = null
    avatarLoadError.value = false
    error.value = ''
    try {
      const result = await invoke<ArtistDetail>('image_artist_detail_command', { imageId: id })
      if (current !== request) return
      detail.value = result
      if (result.artist && (result.artist.profileSyncStatus ?? 'none') === 'none' && props.autoSyncEnabled) {
        void invoke('prioritize_artist_profile_sync_command', { artistId: result.artist.id }).catch(() => {})
      }
    } catch (err) {
      if (current === request) error.value = String(err)
    }
  },
  { immediate: true },
)

async function run(action: () => Promise<void>) {
  if (busy.value) return
  busy.value = true
  error.value = ''
  try {
    await action()
  } catch (err) {
    error.value = String(err)
  } finally {
    busy.value = false
  }
}

function toggleMenu() {
  if (menu.value) {
    menu.value = false
    editor.value = null
    return
  }
  menu.value = true
}

async function begin(kind: 'artist' | 'nickname') {
  editor.value = kind
  draft.value = kind === 'nickname' ? detail.value?.artist?.nickname ?? '' : detail.value?.artist?.handle ?? ''
  await nextTick()
  input.value?.focus()
}

function save() {
  if (!editor.value) return
  const kind = editor.value
  const value = draft.value
  void run(async () => {
    if (kind === 'artist') {
      detail.value = await invoke<ArtistDetail>('set_image_artist_command', {
        imageId: props.imageId,
        mode: 'manual',
        handle: value,
      })
      emit('changed', detail.value.artist ?? undefined)
    } else if (detail.value?.artist) {
      await invoke('set_artist_nickname_command', { artistId: detail.value.artist.id, nickname: value })
      const trimmed = value.trim() || null
      detail.value = {
        ...detail.value,
        artist: { ...detail.value.artist, nickname: trimmed },
      }
      emit('changed', detail.value.artist ?? undefined)
    }
    editor.value = null
  })
}

function setMode(mode: 'auto' | 'unknown') {
  menu.value = false
  editor.value = null
  void run(async () => {
    detail.value = await invoke<ArtistDetail>('set_image_artist_command', {
      imageId: props.imageId,
      mode,
      handle: null,
    })
    emit('changed', detail.value.artist ?? undefined)
  })
}

function markAsRepost() {
  const artist = detail.value?.artist
  if (!artist) return
  menu.value = false
  editor.value = null
  void run(async () => {
    const result = await invoke<MarkRepostResult>('mark_account_as_repost_command', {
      handle: artist.handle,
      imageId: props.imageId,
    })
    detail.value = result.detail
    emit('configUpdated', result.config)
    emit('changed', result.detail.artist ?? undefined)
  })
}

function openX(account: ArtistAccount) {
  void run(async () => {
    await invoke('open_artist_x_profile_command', { handle: account.handle })
  })
}

async function refreshProfile() {
  const artist = detail.value?.artist
  if (!artist || busy.value || refreshing.value) return
  refreshing.value = true
  error.value = ''
  try {
    const result = await invoke<RefreshArtistProfileResult>('refresh_artist_profile_command', {
      artistId: artist.id,
      imageId: props.imageId,
    })
    avatarLoadError.value = false
    if (result.detail) {
      detail.value = result.detail
    } else if (detail.value) {
      detail.value = { ...detail.value, artist: result.account }
    }
    emit('changed', result.account)
  } catch (err) {
    error.value = String(err)
  } finally {
    refreshing.value = false
  }
}

function toggleFavorite() {
  const artist = detail.value?.artist
  if (!artist || busy.value) return
  void run(async () => {
    const updated = await invoke<ArtistAccount>('set_artist_favorite_command', {
      artistId: artist.id,
      isFavorite: !artist.isFavorite,
    })
    if (detail.value?.artist?.id === updated.id) {
      detail.value = { ...detail.value, artist: updated }
    }
    emit('changed', updated)
  })
}
</script>

<template>
  <div v-if="detail || error" class="artist-card">
    <!-- 状态 1 & 2：已关联画师（可选附带独立来源账号） -->
    <div v-if="detail?.artist" class="artist-card__box">
      <div class="artist-card__header">
        <div
          class="artist-card__avatar"
          :class="{ 'has-image': Boolean(avatarSrc) }"
          :style="avatarSrc ? undefined : { background: avatarBadgeColor }"
          aria-hidden="true"
        >
          <img
            v-if="avatarSrc"
            :src="avatarSrc"
            alt=""
            class="artist-card__avatar-img"
            draggable="false"
            @error="avatarLoadError = true"
          />
          <template v-else>{{ avatarInitial }}</template>
        </div>
        <div class="artist-card__identity">
          <div class="artist-card__name" :title="artistName(detail.artist)">
            {{ artistName(detail.artist) }}
          </div>
          <div class="artist-card__sub">
            {{ artistSubtitle }}
          </div>
        </div>
        <button
          type="button"
          class="artist-card__icon-btn"
          :class="{ 'is-favorited': detail.artist.isFavorite }"
          :title="detail.artist.isFavorite ? '取消收藏画师' : '收藏画师'"
          :aria-label="detail.artist.isFavorite ? '取消收藏画师' : '收藏画师'"
          :disabled="busy"
          @click="toggleFavorite()"
        >
          <Star
            :theme="detail.artist.isFavorite ? 'filled' : 'outline'"
            :size="16"
            :stroke-width="3"
            :fill="['currentColor']"
            aria-hidden="true"
          />
        </button>
        <button
          type="button"
          class="artist-card__icon-btn"
          :class="{ 'is-open': menu }"
          :title="menu ? '收起画师选项' : '展开画师选项'"
          :aria-label="menu ? '收起画师选项' : '展开画师选项'"
          :aria-expanded="menu"
          :disabled="busy"
          @click="toggleMenu()"
        >
          <Down
            class="artist-card__toggle-chevron"
            theme="outline"
            :size="17"
            :stroke-width="3"
            :fill="['currentColor']"
            aria-hidden="true"
          />
        </button>
      </div>

      <!-- 两个清晰分离的主操作按钮：软件内筛选 vs 跳转 X 主页 -->
      <div class="artist-card__actions">
        <button
          type="button"
          class="artist-card__action-btn is-primary"
          :disabled="busy"
          title="在软件图库中查看该画师全部作品"
          @click="emit('browse', detail.artist)"
        >
          <Search theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
          <span>看全部 ({{ detail.artistImageCount }})</span>
        </button>
        <button
          type="button"
          class="artist-card__action-btn"
          :disabled="busy"
          :title="`打开 https://x.com/${detail.artist.handle}`"
          @click="openX(detail.artist)"
        >
          <span>X 主页</span>
          <LinkOut theme="outline" :size="15" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
        </button>
      </div>

      <!-- 独立来源账号注脚 -->
      <div v-if="separateSource" class="artist-card__source-row">
        <span class="artist-card__source-text">来源账号 @{{ separateSource.handle }}</span>
        <button
          type="button"
          class="artist-card__source-link"
          :disabled="busy"
          :title="`打开来源账号 https://x.com/${separateSource.handle}`"
          @click="openX(separateSource)"
        >
          <span>打开</span>
          <LinkOut theme="outline" :size="14" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
        </button>
      </div>

      <!-- 展开的更多操作菜单 -->
      <div v-if="menu" class="artist-card__menu">
        <button type="button" :disabled="busy || refreshing" @click="refreshProfile()">
          <Refresh theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
          <span>{{ refreshing ? '正在刷新 X 资料…' : '刷新 X 资料' }}</span>
        </button>
        <button type="button" :class="{ 'is-active': editor === 'nickname' }" :disabled="busy" @click="begin('nickname')">
          <Edit theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
          <span>编辑本地昵称（全部作品生效）</span>
        </button>
        <button type="button" :class="{ 'is-active': editor === 'artist' }" :disabled="busy" @click="begin('artist')">
          <Switch theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
          <span>更改这张图的画师 ID</span>
        </button>
        <button type="button" class="is-warn" :disabled="busy" @click="markAsRepost()">
          <Inbox theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
          <span>标记 @{{ detail.artist.handle }} 为搬运/来源号</span>
        </button>
        <button v-if="detail.mode !== 'unknown'" type="button" class="is-danger" :disabled="busy" @click="setMode('unknown')">
          <Close theme="outline" :size="15" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
          <span>设为画师未知</span>
        </button>
        <button v-if="detail.mode !== 'auto'" type="button" :disabled="busy" @click="setMode('auto')">
          <span>恢复自动识别</span>
        </button>
      </div>
    </div>

    <!-- 状态 3：仅识别到搬运/来源号 -->
    <div v-else-if="detail && separateSource" class="artist-card__box">
      <div class="artist-card__source-only-head">
        <div class="artist-card__identity">
          <div class="artist-card__name">作者未知（来自搬运/来源号）</div>
          <div class="artist-card__sub">来源 @{{ separateSource.handle }}</div>
        </div>
        <button
          type="button"
          class="artist-card__pill-btn"
          :disabled="busy"
          :title="`打开来源账号 https://x.com/${separateSource.handle}`"
          @click="openX(separateSource)"
        >
          <span>来源</span>
          <LinkOut theme="outline" :size="14" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
        </button>
      </div>
      <div class="artist-card__source-only-actions">
        <button type="button" class="artist-card__action-btn is-primary" :disabled="busy" @click="begin('artist')">
          <Plus theme="outline" :size="15" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
          <span>手动指定真正的画师</span>
        </button>
        <button
          v-if="detail.mode !== 'auto'"
          type="button"
          class="artist-card__pill-btn"
          :disabled="busy"
          @click="setMode('auto')"
        >
          恢复自动
        </button>
      </div>
    </div>

    <!-- 状态 4：未识别到画师 -->
    <div v-else-if="detail" class="artist-card__empty">
      <span class="artist-card__sub">{{ detail.mode === 'unknown' ? '已设为画师未知' : '未识别到画师' }}</span>
      <div class="artist-card__empty-actions">
        <button
          v-if="detail.mode !== 'auto'"
          type="button"
          class="artist-card__pill-btn"
          :disabled="busy"
          @click="setMode('auto')"
        >
          恢复自动
        </button>
        <button type="button" class="artist-card__action-btn is-primary is-compact" :disabled="busy" @click="begin('artist')">
          <Plus theme="outline" :size="14" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
          <span>关联画师</span>
        </button>
      </div>
    </div>

    <!-- 行内编辑框 -->
    <form v-if="editor" class="artist-card__editor" @submit.prevent="save">
      <label class="artist-card__editor-field">
        <span>{{ editor === 'artist' ? '指定这张图的画师（X 账号 ID）' : '编辑画师本地昵称（全部作品生效）' }}</span>
        <input
          ref="input"
          v-model="draft"
          class="folder-input"
          type="text"
          autocomplete="off"
          :maxlength="editor === 'artist' ? 32 : 80"
          :placeholder="editor === 'artist' ? '例如：totomoto_illust' : '留空则显示 @ID'"
          @keydown.esc.stop.prevent="editor = null"
        />
      </label>
      <div class="artist-card__editor-actions">
        <button type="button" class="secondary-button" :disabled="busy" @click="editor = null">取消</button>
        <button
          type="submit"
          class="primary-button"
          :disabled="busy || (editor === 'artist' && !draft.trim())"
        >
          保存
        </button>
      </div>
    </form>

    <p v-if="error" class="artist-card__error" role="alert">{{ error }}</p>
  </div>
</template>

<style scoped>
.artist-card {
  display: grid;
  gap: 8px;
  min-width: 0;
}

.artist-card__box {
  display: grid;
  gap: 10px;
  padding: 11px 12px;
  border-radius: 10px;
  border: 1px solid color-mix(in srgb, currentColor 12%, transparent);
  background: color-mix(in srgb, currentColor 4%, transparent);
  min-width: 0;
}

.artist-card__header {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.artist-card__avatar {
  width: 36px;
  height: 36px;
  flex: 0 0 36px;
  border-radius: 8px;
  overflow: hidden;
  display: grid;
  place-items: center;
  color: #ffffff;
  font-size: 14px;
  font-weight: 700;
}

.artist-card__avatar.has-image {
  background: var(--illu-surface-3);
}

.artist-card__avatar-img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}

.artist-card__identity {
  min-width: 0;
  flex: 1;
  display: grid;
  gap: 1px;
}

.artist-card__name {
  font-size: 13px;
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.artist-card__sub {
  font-size: 12px;
  opacity: 0.72;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.artist-card__icon-btn {
  width: 30px;
  height: 30px;
  flex: 0 0 30px;
  padding: 0;
  border: 0;
  border-radius: 7px;
  background: transparent;
  color: inherit;
  opacity: 0.78;
  display: grid;
  place-items: center;
  cursor: pointer;
  transition:
    background 140ms ease,
    color 140ms ease,
    opacity 140ms ease;
}

.artist-card__icon-btn:hover {
  opacity: 1;
  background: color-mix(in srgb, currentColor 9%, transparent);
}

.artist-card__icon-btn.is-open {
  opacity: 1;
  background: var(--illu-accent-soft);
  color: var(--illu-accent-text);
}

.artist-card__icon-btn.is-favorited {
  opacity: 1;
  color: var(--illu-fav);
}

.artist-card__icon-btn.is-favorited:hover {
  background: var(--illu-fav-soft);
  color: var(--illu-fav);
}

.artist-card__toggle-chevron {
  transition: transform 160ms ease;
}

.artist-card__icon-btn.is-open .artist-card__toggle-chevron {
  transform: rotate(180deg);
}

.artist-card__actions {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}

.artist-card__action-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  padding: 6px 10px;
  border-radius: 8px;
  border: 1px solid color-mix(in srgb, currentColor 15%, transparent);
  background: color-mix(in srgb, currentColor 5%, transparent);
  color: inherit;
  font-size: 12px;
  font-weight: 500;
  cursor: pointer;
  transition: background 140ms ease, border-color 140ms ease;
}

.artist-card__action-btn:hover {
  background: color-mix(in srgb, currentColor 10%, transparent);
}

.artist-card__action-btn.is-primary {
  border-color: var(--illu-accent-border);
  background: var(--illu-accent-soft);
  color: var(--illu-accent-text);
}

.artist-card__action-btn.is-primary:hover {
  filter: brightness(1.06);
}

.artist-card__action-btn.is-compact {
  padding: 4px 10px;
}

.artist-card__source-row {
  padding-top: 8px;
  border-top: 1px solid color-mix(in srgb, currentColor 10%, transparent);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  font-size: 12px;
}

.artist-card__source-text {
  opacity: 0.72;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.artist-card__source-link {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 2px 6px;
  border: 0;
  border-radius: 5px;
  background: transparent;
  color: inherit;
  opacity: 0.85;
  font-size: 12px;
  cursor: pointer;
  flex-shrink: 0;
}

.artist-card__source-link:hover {
  opacity: 1;
  background: color-mix(in srgb, currentColor 9%, transparent);
}

.artist-card__menu {
  padding-top: 8px;
  border-top: 1px solid color-mix(in srgb, currentColor 10%, transparent);
  display: grid;
  gap: 2px;
}

.artist-card__menu button {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 6px 8px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: inherit;
  font-size: 12px;
  text-align: left;
  cursor: pointer;
}

.artist-card__menu button:hover {
  background: color-mix(in srgb, currentColor 8%, transparent);
}

.artist-card__menu button.is-active {
  background: var(--illu-accent-soft);
  color: var(--illu-accent-text);
  font-weight: 500;
}

.artist-card__menu button.is-warn {
  color: var(--illu-warn);
}

.artist-card__menu button.is-danger {
  color: var(--illu-danger);
}

.artist-card__source-only-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.artist-card__source-only-actions {
  display: flex;
  align-items: center;
  gap: 6px;
}

.artist-card__source-only-actions .artist-card__action-btn {
  flex: 1;
}

.artist-card__pill-btn {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 4px 8px;
  border-radius: 7px;
  border: 1px solid color-mix(in srgb, currentColor 16%, transparent);
  background: transparent;
  color: inherit;
  font-size: 12px;
  cursor: pointer;
  flex-shrink: 0;
}

.artist-card__pill-btn:hover {
  background: color-mix(in srgb, currentColor 8%, transparent);
}

.artist-card__empty {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 8px 11px;
  border-radius: 10px;
  border: 1px dashed color-mix(in srgb, currentColor 18%, transparent);
  background: color-mix(in srgb, currentColor 3%, transparent);
}

.artist-card__empty-actions {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.artist-card__editor {
  display: grid;
  gap: 8px;
  padding: 10px 12px;
  border-radius: 10px;
  border: 1px solid var(--illu-accent-border);
  background: var(--illu-surface-2);
}

.artist-card__editor-field {
  display: grid;
  gap: 6px;
  font-size: 12px;
}

.artist-card__editor-field .folder-input {
  width: 100%;
  box-sizing: border-box;
}

.artist-card__editor-actions {
  display: flex;
  justify-content: flex-end;
  gap: 6px;
}

.artist-card__error {
  margin: 0;
  font-size: 12px;
  color: var(--illu-danger);
  overflow-wrap: anywhere;
}
</style>
