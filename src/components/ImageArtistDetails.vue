<script setup lang="ts">
import { invoke } from '@tauri-apps/api/core'
import People from '@icon-park/vue-next/es/icons/People'
import More from '@icon-park/vue-next/es/icons/More'
import LinkOut from '@icon-park/vue-next/es/icons/LinkOut'
import { computed, nextTick, ref, watch } from 'vue'
import { artistName, type ArtistAccount, type ArtistDetail } from '../types/artists'

const props = defineProps<{ imageId: string }>()
const emit = defineEmits<{ browse: [account: ArtistAccount]; changed: [renamed?: ArtistAccount] }>()
const detail = ref<ArtistDetail | null>(null)
const error = ref('')
const busy = ref(false)
const menu = ref(false)
const editor = ref<'artist' | 'nickname' | null>(null)
const draft = ref('')
const input = ref<HTMLInputElement | null>(null)
const account = computed(() => detail.value?.artist || detail.value?.source || null)
const separateSource = computed(() => {
  const data = detail.value
  return data?.artist && data?.source && data.artist.id !== data.source.id ? data.source : null
})

function read() {
  return invoke<ArtistDetail>('image_artist_detail_command', { imageId: props.imageId })
}
watch(() => props.imageId, async (id) => {
  detail.value = null
  error.value = ''
  try {
    const result = await read()
    if (id === props.imageId) detail.value = result
  } catch (err) {
    if (id === props.imageId) error.value = String(err)
  }
}, { immediate: true })

async function run(action: () => Promise<void>) {
  if (busy.value) return
  busy.value = true
  menu.value = false
  error.value = ''
  try { await action() }
  catch (err) { error.value = String(err) }
  finally { busy.value = false }
}

function begin(kind: 'artist' | 'nickname') {
  menu.value = false
  error.value = ''
  editor.value = kind
  draft.value = kind === 'nickname' ? detail.value?.artist?.nickname ?? '' : account.value?.handle ?? ''
  void nextTick(() => {
    input.value?.focus()
    input.value?.select()
  })
}

function setMode(mode: ArtistDetail['mode'], handle: string | null = null) {
  return run(async () => {
    detail.value = await invoke<ArtistDetail>('set_image_artist_command', { imageId: props.imageId, mode, handle })
    editor.value = null
    emit('changed')
  })
}

function save() {
  if (editor.value === 'artist') return setMode('manual', draft.value)
  const artist = detail.value?.artist
  if (!artist || editor.value !== 'nickname') return
  return run(async () => {
    await invoke('set_artist_nickname_command', { artistId: artist.id, nickname: draft.value })
    detail.value = await read()
    editor.value = null
    emit('changed', detail.value.artist ?? undefined)
  })
}

function openX(target: ArtistAccount) {
  return run(async () => { await invoke('open_artist_x_profile_command', { handle: target.handle }) })
}
</script>

<template>
  <div class="artist-profile">
    <div v-if="detail" class="artist-profile__row">
      <span v-if="account" class="artist-profile__avatar" aria-hidden="true"><People :size="19" /></span>
      <span v-if="account" class="artist-profile__identity">
        <button v-if="detail.artist" type="button" class="artist-profile__name" title="查看画师作品"
          @click="emit('browse', detail.artist)">{{ artistName(detail.artist) }}</button>
        <span v-else class="artist-profile__hint">来源账号</span>
        <span v-if="!detail.artist || account.nickname" class="artist-profile__hint">@{{ account.handle }}</span>
      </span>
      <button v-if="account" type="button" class="artist-profile__icon" title="在 X 中打开" aria-label="在 X 中打开"
        :disabled="busy" @click="openX(account)"><LinkOut :size="16" /></button>
      <button v-if="!detail.artist" type="button" class="artist-profile__add" :disabled="busy"
        @click="begin('artist')">{{ detail.mode === 'unknown' ? '作者未知 · 添加画师' : '添加画师' }}</button>
      <button type="button" class="artist-profile__icon" title="画师选项" aria-label="画师选项" :aria-expanded="menu"
        :disabled="busy" @click="menu = !menu"><More :size="17" /></button>
    </div>
    <div v-if="separateSource" class="artist-profile__row artist-profile__source">
      <span class="artist-profile__hint">来源账号 @{{ separateSource.handle }}</span>
      <button type="button" class="artist-profile__icon" title="在 X 中打开来源账号" aria-label="在 X 中打开来源账号"
        :disabled="busy" @click="openX(separateSource)"><LinkOut :size="14" /></button>
    </div>
    <div v-if="menu && detail" class="artist-profile__menu">
      <button type="button" @click="begin('artist')">{{ detail.artist ? '更改这张图的作者' : '添加画师' }}</button>
      <button v-if="detail.mode !== 'unknown'" type="button" @click="setMode('unknown')">将这张图的作者设为未知</button>
      <button v-if="detail.mode !== 'auto'" type="button" @click="setMode('auto')">恢复自动识别</button>
      <button v-if="detail.artist" type="button" @click="begin('nickname')">编辑画师昵称（全部作品）</button>
    </div>
    <form v-if="editor" class="artist-profile__editor" @submit.prevent="save">
      <label>
        <span>{{ editor === 'artist' ? '这张图的作者（X 账号）' : '画师昵称（对全部作品生效）' }}</span>
        <input ref="input" v-model="draft" class="folder-input" type="text" autocomplete="off"
          :maxlength="editor === 'artist' ? 16 : 80" :placeholder="editor === 'artist' ? '@账号' : '留空显示 @账号'" />
      </label>
      <div class="artist-profile__editor-actions">
        <button class="secondary-button" type="button" :disabled="busy" @click="editor = null">取消</button>
        <button class="primary-button" type="submit" :disabled="busy || (editor === 'artist' && !draft.trim())">保存</button>
      </div>
    </form>
    <p v-if="error" class="artist-profile__error" role="alert">{{ error }}</p>
  </div>
</template>

<style scoped>
.artist-profile { min-width: 0; display: grid; gap: 6px; margin-block: 5px; }
.artist-profile__row { display: flex; align-items: center; gap: 6px; min-width: 0; flex-wrap: wrap; }
.artist-profile__avatar {
  width: 36px;
  height: 36px;
  flex: 0 0 36px;
  display: grid;
  place-items: center;
  border-radius: 6px;
  background: color-mix(in srgb, currentColor 10%, transparent);
}
.artist-profile__identity { display: grid; min-width: 0; flex: 1 1 70px; }
.artist-profile__name, .artist-profile__icon, .artist-profile__add, .artist-profile__menu button {
  color: inherit;
  background: transparent;
  border: 0;
  border-radius: 5px;
  cursor: pointer;
  text-align: start;
}
.artist-profile__name, .artist-profile__add, .artist-profile__menu button { font-size: 12px; padding: 4px; overflow-wrap: anywhere; }
.artist-profile__name { font-weight: 650; padding: 0; }
.artist-profile__name:hover, .artist-profile__add:hover, .artist-profile__icon:hover, .artist-profile__menu button:hover {
  background: color-mix(in srgb, currentColor 9%, transparent);
}
.artist-profile__hint { color: inherit; opacity: .76; font-size: 11px; overflow-wrap: anywhere; }
.artist-profile__icon { flex: 0 0 26px; width: 26px; height: 26px; padding: 0; display: grid; place-items: center; }
.artist-profile__source { padding-inline-start: 3px; }
.artist-profile__menu, .artist-profile__editor { display: grid; gap: 4px; min-width: 0; font-size: 12px; }
.artist-profile__editor label { display: grid; gap: 5px; min-width: 0; }
.artist-profile__editor .folder-input { width: 100%; min-width: 0; box-sizing: border-box; }
.artist-profile__editor-actions { display: flex; justify-content: flex-end; flex-wrap: wrap; gap: 6px; }
.artist-profile__error { margin: 0; font-size: 12px; color: #d35e61; overflow-wrap: anywhere; }
</style>
