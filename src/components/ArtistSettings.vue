<script setup lang="ts">
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import Close from '@icon-park/vue-next/es/icons/Close'
import Down from '@icon-park/vue-next/es/icons/Down'
import Plus from '@icon-park/vue-next/es/icons/Plus'
import Up from '@icon-park/vue-next/es/icons/Up'
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import type {
  ArtistConfig,
  ArtistProfileSyncStatus,
  ArtistRecognitionReport,
  ArtistRole,
  ArtistRule,
  ArtistSampleMatch,
} from '../types/artists'
import SettingsSwitch from './SettingsSwitch.vue'

const props = defineProps<{ config: ArtistConfig | null }>()
const emit = defineEmits<{ saved: [config: ArtistConfig]; applied: [] }>()

const PRESETS = [
  {
    key: 'datetime',
    label: '{date-time}_{user-id}_{file-name}',
    pattern: '^\\d{8}-\\d{6}_(?<handle>[A-Za-z0-9_]+)_[A-Za-z0-9-]+$',
  },
  {
    key: 'at-prefix',
    label: '@user-id 开头',
    pattern: '^@(?<handle>[A-Za-z0-9_]+)(?:$|[ \\t_-].*)',
  },
  {
    key: 'twitter-prefix',
    label: 'twitter_id_作品id',
    pattern: '^twitter_(?<handle>[A-Za-z0-9_]+)_\\d+',
  },
] as const

const rules = ref<ArtistRule[]>([])
const repostHandles = ref<string[]>([])
const autoSyncProfiles = ref(true)
const repostInput = ref('')
const sampleText = ref(
  '20261121-121040_totomoto_illust_HXpdwAUa8AAnobx.jpg\n20261121-110019_tetosigure_HXo5ExsagAE3Ta3.png\n20261121-130500_anime_repost_bot_HX99x88y77z.jpg',
)
const samples = ref<ArtistSampleMatch[] | null>(null)
const sampleError = ref('')
const preview = ref<ArtistRecognitionReport | null>(null)
const applied = ref<ArtistRecognitionReport | null>(null)
const syncStatus = ref<ArtistProfileSyncStatus | null>(null)
const syncActionBusy = ref(false)
const busy = ref(false)
const error = ref('')

let sampleDebounceTimer: number | null = null
let sampleRequestSeq = 0
let syncPollTimer: number | null = null
let unlistenProfileUpdated: UnlistenFn | null = null

const syncProgressPercent = computed(() => {
  const status = syncStatus.value
  if (!status || status.totalArtists <= 0) return 0
  return Math.min(100, Math.round((status.syncedArtists / status.totalArtists) * 100))
})

const dirty = computed(() => {
  if (!props.config) return false
  return (
    JSON.stringify(rules.value) !== JSON.stringify(props.config.rules) ||
    JSON.stringify(repostHandles.value) !== JSON.stringify(props.config.repostHandles ?? [])
  )
})

const roleLabel = (role: ArtistRole | null) => (role === 'artist' ? '画师' : '来源账号')

watch(
  () => props.config,
  (next) => {
    rules.value = next?.rules.map((rule) => ({ ...rule })) ?? []
    repostHandles.value = [...(next?.repostHandles ?? [])]
    autoSyncProfiles.value = next?.autoSyncProfiles ?? true
    preview.value = null
    applied.value = null
    error.value = ''
    scheduleLiveSamplePreview()
    void refreshSyncStatus()
  },
  { immediate: true },
)

watch(
  [rules, repostHandles, sampleText],
  () => {
    preview.value = null
    applied.value = null
    scheduleLiveSamplePreview()
  },
  { deep: true },
)

onMounted(async () => {
  await refreshSyncStatus()
  try {
    unlistenProfileUpdated = await listen('artist-profile-updated', () => {
      void refreshSyncStatus()
    })
  } catch {
    // Non-Tauri environment fallback
  }
})

onBeforeUnmount(() => {
  if (sampleDebounceTimer !== null) {
    window.clearTimeout(sampleDebounceTimer)
  }
  stopSyncPolling()
  if (unlistenProfileUpdated) {
    unlistenProfileUpdated()
    unlistenProfileUpdated = null
  }
})

function stopSyncPolling() {
  if (syncPollTimer !== null) {
    window.clearInterval(syncPollTimer)
    syncPollTimer = null
  }
}

function updateSyncPolling(running: boolean) {
  if (running && syncPollTimer === null) {
    syncPollTimer = window.setInterval(() => {
      void refreshSyncStatus()
    }, 1500)
  } else if (!running) {
    stopSyncPolling()
  }
}

async function refreshSyncStatus() {
  try {
    const status = await invoke<ArtistProfileSyncStatus>('artist_profile_sync_status_command')
    syncStatus.value = status
    updateSyncPolling(status.running)
  } catch {
    stopSyncPolling()
  }
}

async function startSyncNow() {
  if (syncActionBusy.value) return
  syncActionBusy.value = true
  error.value = ''
  try {
    const status = await invoke<ArtistProfileSyncStatus>('start_artist_profile_sync_command')
    syncStatus.value = status
    updateSyncPolling(status.running)
  } catch (err) {
    error.value = String(err)
  } finally {
    syncActionBusy.value = false
  }
}

async function pauseSyncNow() {
  if (syncActionBusy.value) return
  syncActionBusy.value = true
  try {
    const status = await invoke<ArtistProfileSyncStatus>('pause_artist_profile_sync_command')
    syncStatus.value = status
    updateSyncPolling(status.running)
  } catch (err) {
    error.value = String(err)
  } finally {
    syncActionBusy.value = false
  }
}

function scheduleLiveSamplePreview() {
  if (sampleDebounceTimer !== null) {
    window.clearTimeout(sampleDebounceTimer)
  }
  sampleDebounceTimer = window.setTimeout(() => {
    sampleDebounceTimer = null
    void runLiveSamplePreview()
  }, 160)
}

async function runLiveSamplePreview() {
  const names = sampleText.value.trim()
  if (!names) {
    samples.value = []
    sampleError.value = ''
    return
  }
  const seq = ++sampleRequestSeq
  try {
    const result = await invoke<ArtistSampleMatch[]>('preview_artist_samples_command', {
      rules: rules.value,
      repostHandles: repostHandles.value,
      names: sampleText.value,
    })
    if (seq !== sampleRequestSeq) return
    samples.value = result
    sampleError.value = ''
  } catch (err) {
    if (seq !== sampleRequestSeq) return
    samples.value = null
    sampleError.value = String(err)
  }
}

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

async function persistConfig(
  enabled: boolean,
  currentRules: ArtistRule[],
  currentReposts: string[],
  currentAutoSync = autoSyncProfiles.value,
) {
  const saved = await invoke<ArtistConfig>('save_artist_settings_command', {
    config: {
      enabled,
      rules: currentRules.map((rule) => ({ ...rule })),
      repostHandles: [...currentReposts],
      autoSyncProfiles: currentAutoSync,
    },
  })
  emit('saved', saved)
  await refreshSyncStatus()
  return saved
}

function toggleEnabled(enabled: boolean) {
  if (!props.config) return
  void run(async () => {
    await persistConfig(enabled, rules.value, repostHandles.value, autoSyncProfiles.value)
  })
}

function toggleAutoSync(next: boolean) {
  if (!props.config) return
  autoSyncProfiles.value = next
  void run(async () => {
    await persistConfig(props.config!.enabled, rules.value, repostHandles.value, next)
  })
}

function addRule(pattern = '') {
  rules.value.push({ pattern, role: 'artist' })
}

function applyPreset(pattern: string) {
  if (!rules.value.some((rule) => rule.pattern === pattern)) {
    rules.value.unshift({ pattern, role: 'artist' })
  }
}

function removeRule(index: number) {
  rules.value.splice(index, 1)
}

function move(index: number, step: number) {
  const other = index + step
  if (other < 0 || other >= rules.value.length) return
  const [rule] = rules.value.splice(index, 1)
  if (rule) rules.value.splice(other, 0, rule)
}

function addRepostAccount() {
  const cleaned = repostInput.value.trim().replace(/^@+/, '').toLowerCase()
  if (!cleaned) return
  if (!repostHandles.value.includes(cleaned)) {
    repostHandles.value.push(cleaned)
  }
  repostInput.value = ''
}

function removeRepostAccount(index: number) {
  repostHandles.value.splice(index, 1)
}

function recognizeLibrary(apply: boolean) {
  if (!props.config?.enabled) return
  void run(async () => {
    if (dirty.value) {
      await persistConfig(true, rules.value, repostHandles.value)
    }
    const result = await invoke<ArtistRecognitionReport>('recognize_library_artists_command', { apply })
    if (!apply) {
      preview.value = result
      applied.value = null
    } else {
      applied.value = result
      preview.value = null
      emit('applied')
      await refreshSyncStatus()
    }
  })
}

function saveConfigOnly() {
  if (!props.config) return
  void run(async () => {
    await persistConfig(props.config!.enabled, rules.value, repostHandles.value)
  })
}
</script>

<template>
  <div class="artist-settings">
    <div v-if="config" class="settings-card settings-card--divided">
      <SettingsSwitch
        label="启用画师识别模块"
        badge="高阶功能"
        description="从本地文件名解析 X 画师 ID，纯本地运行；关闭时详情页不会出现画师卡片。"
        :checked="config.enabled"
        :disabled="busy"
        @change="toggleEnabled"
      />
      <SettingsSwitch
        v-if="config.enabled"
        label="自动从 X 同步画师昵称与头像"
        description="识别出画师后在后台以约 1.2 秒/人的速度自动补全一次并缓存在本地；连续断网或限流时自动暂停，不会覆盖手动备注。"
        :checked="autoSyncProfiles"
        :disabled="busy"
        @change="toggleAutoSync"
      />
      <div
        v-if="
          config.enabled &&
          syncStatus &&
          (syncStatus.totalArtists > 0 || syncStatus.running || syncStatus.paused)
        "
        class="artist-settings__sync-bar"
      >
        <div class="artist-settings__sync-head">
          <div class="artist-settings__sync-copy">
            <span class="settings-card__title">
              已同步 {{ syncStatus.syncedArtists }} / {{ syncStatus.totalArtists }} 位画师
              <template v-if="syncStatus.running && syncStatus.lastHandle">
                · 正在同步 @{{ syncStatus.lastHandle }}
              </template>
            </span>
            <p v-if="syncStatus.paused && syncStatus.pauseReason" class="settings-card__subtitle">
              {{ syncStatus.pauseReason }}
            </p>
            <p v-else-if="syncStatus.pendingArtists === 0 && syncStatus.totalArtists > 0" class="settings-card__subtitle">
              全部画师资料已缓存在本地，后续不再重复请求；需要更新时可在详情页点击“刷新 X 资料”。
            </p>
          </div>
          <div class="artist-settings__sync-actions">
            <button
              v-if="syncStatus.running"
              type="button"
              class="secondary-button"
              :disabled="syncActionBusy"
              @click="pauseSyncNow()"
            >
              暂停
            </button>
            <button
              v-else-if="autoSyncProfiles && (syncStatus.pendingArtists > 0 || syncStatus.paused)"
              type="button"
              class="secondary-button"
              :disabled="syncActionBusy"
              @click="startSyncNow()"
            >
              {{ syncStatus.paused ? '继续同步' : '立即同步' }}
            </button>
          </div>
        </div>
        <div
          v-if="syncStatus.totalArtists > 0 && (syncStatus.running || syncStatus.pendingArtists > 0)"
          class="settings__progressbar"
          role="progressbar"
          :aria-valuenow="syncProgressPercent"
          aria-valuemin="0"
          aria-valuemax="100"
        >
          <div class="settings__progressbar-fill" :style="{ width: `${syncProgressPercent}%` }" />
        </div>
      </div>
    </div>
    <p v-else class="settings__progress" role="status">正在读取画师设置…</p>

    <template v-if="config?.enabled">
      <!-- 卡片 1：文件名识别规则 + 实时试跑 -->
      <div class="settings-card settings-card--padded">
        <div class="artist-settings__card-head">
          <div>
            <div class="settings-card__title">文件名识别规则</div>
            <p class="settings-card__subtitle">
              按顺序命中第一条；去扩展名后匹配，需包含命名捕获组 <code>(?&lt;handle&gt;...)</code> 或
              <code>(?P&lt;handle&gt;...)</code>。
            </p>
          </div>
          <button
            type="button"
            class="secondary-button artist-settings__add-btn"
            :disabled="busy || rules.length >= 32"
            @click="addRule()"
          >
            <Plus theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
            <span>添加规则</span>
          </button>
        </div>

        <div class="artist-settings__presets">
          <span class="artist-settings__presets-label">一键填入预设：</span>
          <button
            v-for="preset in PRESETS"
            :key="preset.key"
            type="button"
            class="artist-settings__preset-chip"
            :class="{ 'is-used': rules.some((r) => r.pattern === preset.pattern) }"
            :disabled="busy"
            @click="applyPreset(preset.pattern)"
          >
            {{ preset.label }}
          </button>
        </div>

        <fieldset class="artist-settings__editor" :disabled="busy">
          <div v-if="rules.length === 0" class="artist-settings__empty-rules">
            还没有文件名规则，可点击上方预设或“添加规则”。
          </div>
          <div v-for="(rule, index) in rules" :key="index" class="artist-settings__rule">
            <span class="artist-settings__rule-index">#{{ index + 1 }}</span>
            <input
              v-model="rule.pattern"
              type="text"
              class="folder-input artist-settings__pattern-input"
              spellcheck="false"
              placeholder="输入正则表达式，例如 ^\d{8}-\d{6}_(?<handle>[A-Za-z0-9_]+)_[A-Za-z0-9-]+$"
              maxlength="4096"
            />
            <select
              v-model="rule.role"
              class="folder-input artist-settings__role-select"
              :aria-label="'规则 ' + (index + 1) + ' 的用途'"
            >
              <option value="artist">识别为画师</option>
              <option value="source">仅来源账号</option>
            </select>
            <div class="artist-settings__rule-btns">
              <button
                type="button"
                class="secondary-button artist-settings__icon"
                title="上移规则"
                aria-label="上移规则"
                :disabled="index === 0"
                @click="move(index, -1)"
              >
                <Up theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
              </button>
              <button
                type="button"
                class="secondary-button artist-settings__icon"
                title="下移规则"
                aria-label="下移规则"
                :disabled="index + 1 === rules.length"
                @click="move(index, 1)"
              >
                <Down theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
              </button>
              <button
                type="button"
                class="danger-button artist-settings__icon"
                title="删除规则"
                aria-label="删除规则"
                @click="removeRule(index)"
              >
                <Close theme="outline" :size="15" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
              </button>
            </div>
          </div>
        </fieldset>

        <!-- 实时试跑测试区 -->
        <div class="artist-settings__live-test">
          <div class="artist-settings__live-head">
            <span class="artist-settings__live-title">实时试跑测试（修改文件名、规则或名单立即查看结果）</span>
          </div>
          <textarea
            v-model="sampleText"
            class="folder-input artist-settings__sample-input"
            rows="3"
            spellcheck="false"
            placeholder="每行输入一个文件名，实时验证识别效果"
          />
          <p v-if="sampleError" class="artist-settings__sample-error" role="alert">{{ sampleError }}</p>
          <div v-else-if="samples && samples.length > 0" class="artist-settings__sample-results">
            <div v-for="(item, idx) in samples" :key="`${idx}-${item.name}`" class="artist-settings__sample-row">
              <span class="artist-settings__sample-name" :title="item.name">{{ item.name }}</span>
              <span
                v-if="item.handle"
                class="artist-settings__sample-badge"
                :class="item.role === 'artist' ? 'is-artist' : 'is-source'"
              >
                {{ roleLabel(item.role) }} @{{ item.handle }}{{ item.repostMatched ? '（命中搬运名单）' : '' }}
              </span>
              <span v-else class="artist-settings__sample-miss">未命中</span>
            </div>
          </div>
        </div>
      </div>

      <!-- 卡片 2：来源账号 / 搬运号名单 -->
      <div class="settings-card settings-card--padded">
        <div>
          <div class="settings-card__title">来源账号 / 搬运号名单（不认作画师）</div>
          <p class="settings-card__subtitle">
            名单内的 X 账号在识别时会自动归类为「来源账号」，避免把搬运号、情报号误当成原作者；也可在图片详情页一键加入。
          </p>
        </div>
        <div class="artist-settings__repost-form">
          <input
            v-model="repostInput"
            type="text"
            class="folder-input"
            placeholder="输入搬运号 ID，例如 anime_repost_bot"
            autocomplete="off"
            @keydown.enter.prevent="addRepostAccount()"
          />
          <button
            type="button"
            class="secondary-button"
            :disabled="busy || !repostInput.trim()"
            @click="addRepostAccount()"
          >
            加入名单
          </button>
        </div>
        <div class="artist-settings__repost-chips">
          <span v-if="repostHandles.length === 0" class="settings-card__subtitle">暂无搬运号</span>
          <span v-for="(acc, index) in repostHandles" :key="acc" class="artist-settings__repost-chip">
            <span>@{{ acc }}</span>
            <button
              type="button"
              class="artist-settings__repost-remove"
              title="从名单移除"
              aria-label="从名单移除"
              :disabled="busy"
              @click="removeRepostAccount(index)"
            >
              <Close theme="outline" :size="13" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
            </button>
          </span>
        </div>
      </div>

      <!-- 卡片 3：保存与应用到现有图库 -->
      <div class="settings-card settings-card--padded">
        <div class="artist-settings__apply-row">
          <div>
            <div class="settings-card__title">扫描现有图库文件名</div>
            <p class="settings-card__subtitle">
              仅更新自动识别结果，不会覆盖你在详情页手动指定的画师。
              <span v-if="dirty" class="artist-settings__dirty-hint">（当前有未保存的规则修改）</span>
            </p>
          </div>
          <div class="artist-settings__apply-actions">
            <button
              v-if="dirty"
              type="button"
              class="secondary-button"
              :disabled="busy"
              @click="saveConfigOnly()"
            >
              仅保存规则
            </button>
            <button type="button" class="secondary-button" :disabled="busy" @click="recognizeLibrary(false)">
              预览命中数
            </button>
            <button type="button" class="primary-button" :disabled="busy" @click="recognizeLibrary(true)">
              保存并应用
            </button>
          </div>
        </div>

        <p v-if="preview" class="settings__progress" role="status">
          预览结果：共 {{ preview.total }} 张图片，预计命中 {{ preview.matched }} 张（{{ preview.uniqueArtists }} 位画师 /
          {{ preview.automaticArtists }} 张自动识别为画师，{{ preview.sourceOnly }} 张归为来源账号，保留
          {{ preview.manualKept }} 张手动设置）。
        </p>
        <p v-if="applied" class="settings__progress" role="status">
          已应用到图库：共扫描 {{ applied.total }} 张图片，命中 {{ applied.matched }} 张（{{ applied.uniqueArtists }} 位画师 /
          {{ applied.automaticArtists }} 张自动识别为画师，{{ applied.sourceOnly }} 张归为来源账号，保留
          {{ applied.manualKept }} 张手动设置）。
        </p>
      </div>
    </template>

    <p v-if="error" class="error" role="alert">{{ error }}</p>
  </div>
</template>

<style scoped>
.artist-settings {
  display: grid;
  gap: 16px;
  min-width: 0;
}

.artist-settings__card-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}

.artist-settings__add-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  flex-shrink: 0;
}

.artist-settings__presets {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

.artist-settings__presets-label {
  font-size: 13px;
  color: var(--illu-text-muted);
}

.artist-settings__preset-chip {
  padding: 6px 12px;
  border-radius: 7px;
  border: 1px solid var(--illu-border);
  background: var(--illu-surface);
  color: var(--illu-text-2);
  font-size: 13px;
  cursor: pointer;
  transition: background 140ms ease, border-color 140ms ease, color 140ms ease;
}

.artist-settings__preset-chip:hover {
  border-color: var(--illu-accent-border);
}

.artist-settings__preset-chip.is-used {
  background: var(--illu-accent-soft);
  border-color: var(--illu-accent-border);
  color: var(--illu-accent-text);
}

.artist-settings__editor {
  border: 0;
  padding: 0;
  margin: 0;
  display: grid;
  gap: 10px;
  min-width: 0;
}

.artist-settings__empty-rules {
  padding: 12px 14px;
  border-radius: 8px;
  border: 1px dashed var(--illu-border);
  font-size: 13px;
  color: var(--illu-text-muted);
}

.artist-settings__rule {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px;
  padding: 10px 12px;
  border-radius: 9px;
  border: 1px solid var(--illu-border-soft);
  background: var(--illu-surface);
}

.artist-settings__rule-index {
  font-size: 12.5px;
  font-weight: 600;
  padding: 3px 8px;
  border-radius: 6px;
  background: var(--illu-surface-3);
  color: var(--illu-text-2);
}

.artist-settings__pattern-input {
  flex: 1 1 240px;
  min-width: 0;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 13px;
}

.artist-settings__role-select {
  width: 140px;
  flex: 0 0 auto;
  font-size: 13px;
}

.artist-settings__rule-btns {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.artist-settings__icon {
  width: 34px;
  height: 34px;
  min-height: 34px;
  padding: 0;
  display: inline-grid;
  place-items: center;
}

.artist-settings__live-test {
  padding-top: 12px;
  border-top: 1px solid var(--illu-border-soft);
  display: grid;
  gap: 10px;
}

.artist-settings__live-title {
  font-size: 13px;
  font-weight: 600;
}

.artist-settings__sample-input {
  width: 100%;
  box-sizing: border-box;
  height: auto;
  min-height: 82px;
  padding: 10px 12px;
  resize: vertical;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 13px;
  line-height: 1.5;
}

.artist-settings__sample-error {
  margin: 0;
  padding: 8px 10px;
  border-radius: 8px;
  font-size: 13px;
  color: var(--illu-danger);
  background: var(--illu-danger-soft);
}

.artist-settings__sample-results {
  display: grid;
  gap: 8px;
}

.artist-settings__sample-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 8px 12px;
  border-radius: 8px;
  border: 1px solid var(--illu-border-soft);
  background: var(--illu-surface);
  font-size: 13px;
}

.artist-settings__sample-name {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  color: var(--illu-text-2);
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  max-width: 440px;
}

.artist-settings__sample-badge {
  padding: 3px 10px;
  border-radius: 999px;
  font-size: 12.5px;
  font-weight: 500;
}

.artist-settings__sample-badge.is-artist {
  background: var(--illu-accent-soft);
  color: var(--illu-accent-text);
}

.artist-settings__sample-badge.is-source {
  background: var(--illu-warn-soft);
  color: var(--illu-warn);
}

.artist-settings__sample-miss {
  color: var(--illu-text-muted);
  font-size: 12.5px;
}

.artist-settings__repost-form {
  display: flex;
  gap: 8px;
}

.artist-settings__repost-form .folder-input {
  flex: 1;
  min-width: 0;
}

.artist-settings__repost-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.artist-settings__repost-chip {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 5px 12px;
  border-radius: 999px;
  border: 1px solid var(--illu-border);
  background: var(--illu-surface);
  color: var(--illu-text);
  font-size: 13px;
}

.artist-settings__repost-remove {
  display: inline-grid;
  place-items: center;
  padding: 0;
  border: 0;
  background: transparent;
  color: inherit;
  opacity: 0.7;
  cursor: pointer;
}

.artist-settings__repost-remove:hover {
  opacity: 1;
}

.artist-settings__apply-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.artist-settings__apply-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.artist-settings__dirty-hint {
  color: var(--illu-warn);
}

.artist-settings__sync-bar {
  padding: 15px 20px;
  display: grid;
  gap: 10px;
}

.artist-settings__sync-head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.artist-settings__sync-copy {
  min-width: 0;
  flex: 1 1 260px;
}

.artist-settings__sync-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-shrink: 0;
}
</style>
