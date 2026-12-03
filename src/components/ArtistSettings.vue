<script setup lang="ts">
import { invoke } from '@tauri-apps/api/core'
import Up from '@icon-park/vue-next/es/icons/Up'
import Down from '@icon-park/vue-next/es/icons/Down'
import Delete from '@icon-park/vue-next/es/icons/Delete'
import { computed, ref, watch } from 'vue'
import type { ArtistConfig, ArtistRole, ArtistRule } from '../types/artists'
import SettingsBinaryChoice from './SettingsBinaryChoice.vue'

const props = defineProps<{ config: ArtistConfig | null }>()
const emit = defineEmits<{ saved: [config: ArtistConfig]; applied: [] }>()
type Sample = { name: string; handle: string | null; role: ArtistRole | null }
type Report = { total: number; matched: number; automaticArtists: number; manualKept: number; examples: Sample[] }
const rules = ref<ArtistRule[]>([])
const sampleText = ref('')
const samples = ref<Sample[] | null>(null)
const preview = ref<Report | null>(null)
const applied = ref<Report | null>(null)
const busy = ref(false)
const error = ref('')
const dirty = computed(() => JSON.stringify(rules.value) !== JSON.stringify(props.config?.rules ?? []))
const roleLabel = (role: ArtistRole | null) => role === 'artist' ? '画师' : '来源账号'

watch(() => props.config, next => {
  rules.value = next?.rules.map(rule => ({ ...rule })) ?? []
  preview.value = null
  applied.value = null
  samples.value = null
}, { immediate: true })
watch(rules, () => { samples.value = null; preview.value = null; applied.value = null }, { deep: true })
watch(sampleText, () => { samples.value = null })

async function run(action: () => Promise<void>) {
  if (busy.value) return
  busy.value = true
  error.value = ''
  try { await action() }
  catch (err) { error.value = String(err) }
  finally { busy.value = false }
}

function save(enabled: boolean, current: ArtistRule[]) {
  const config = { enabled, rules: current.map(rule => ({ ...rule })) }
  return run(async () => {
    await invoke('save_artist_settings_command', { config })
    emit('saved', config)
  })
}

function addRule(pattern = '') {
  rules.value.push({ pattern, role: 'source' })
}

function addPreset() {
  addRule('^@(?P<handle>[A-Za-z0-9_]+)(?:$|[ \\t].*)')
}

function move(index: number, step: number) {
  const other = index + step
  if (other < 0 || other >= rules.value.length) return
  const [rule] = rules.value.splice(index, 1)
  if (rule) rules.value.splice(other, 0, rule)
}

function previewSamples() {
  return run(async () => {
    samples.value = await invoke<Sample[]>('preview_artist_samples_command', { rules: rules.value, names: sampleText.value })
  })
}

function recognizeLibrary(apply: boolean) {
  return run(async () => {
    if (apply && !preview.value) return
    const result = await invoke<Report>('recognize_library_artists_command', { apply })
    if (!apply) {
      preview.value = result
      applied.value = null
    } else {
      applied.value = result
      preview.value = null
      emit('applied')
    }
  })
}
</script>

<template>
  <div class="artist-settings">
    <SettingsBinaryChoice v-if="config" label="本地画师识别" :value="config.enabled"
      @change="save($event, config.rules)" />
    <p v-else class="settings__progress" role="status">正在读取画师设置…</p>

    <template v-if="config?.enabled">
      <h3>文件名规则</h3>
      <p class="settings__progress">按顺序采用第一个有效匹配。预设识别文件名开头的 @账号，后面可接空格和标题。自定义正则须包含命名捕获组 <code>handle</code>。</p>
      <fieldset class="artist-settings__editor" :disabled="busy">
        <div v-for="(rule, index) in rules" :key="index" class="artist-settings__rule">
          <label class="artist-settings__pattern">
            <span>规则 {{ index + 1 }}</span>
            <input v-model="rule.pattern" type="text" class="folder-input" spellcheck="false"
              placeholder="(?P&lt;handle&gt;...)" maxlength="4096" />
          </label>
          <div class="artist-settings__rule-actions">
            <select v-model="rule.role" class="folder-input" :aria-label="'规则 ' + (index + 1) + ' 的用途'">
              <option value="source">仅记录来源账号</option>
              <option value="artist">识别为画师</option>
            </select>
            <button type="button" class="secondary-button artist-settings__icon" title="上移规则" aria-label="上移规则"
              :disabled="index === 0" @click="move(index, -1)"><Up :size="15" /></button>
            <button type="button" class="secondary-button artist-settings__icon" title="下移规则" aria-label="下移规则"
              :disabled="index + 1 === rules.length" @click="move(index, 1)"><Down :size="15" /></button>
            <button type="button" class="secondary-button artist-settings__icon" title="删除规则" aria-label="删除规则"
              @click="rules.splice(index, 1)"><Delete :size="15" /></button>
          </div>
        </div>
        <div class="settings__thumbnail-actions">
          <button type="button" class="secondary-button" :disabled="rules.length >= 32" @click="addPreset">添加 @账号预设</button>
          <button type="button" class="secondary-button" :disabled="rules.length >= 32" @click="addRule()">添加自定义规则</button>
          <button type="button" class="primary-button" :disabled="!dirty" @click="save(true, rules)">保存规则</button>
        </div>
        <label class="artist-settings__pattern">
          <span>文件名样例</span>
          <textarea v-model="sampleText" class="folder-input" rows="4" maxlength="32000" spellcheck="false"
            placeholder="@Example_Art cover.png&#10;@example_art.jpg&#10;no-match.png"></textarea>
        </label>
        <div class="settings__thumbnail-actions">
          <button type="button" class="secondary-button" :disabled="!sampleText.trim()" @click="previewSamples">预览样例</button>
        </div>
      </fieldset>
      <ul v-if="samples" class="artist-settings__results">
        <li v-for="(entry, index) in samples" :key="index">
          <span>{{ entry.name }}</span>
          <strong>{{ entry.handle ? '@' + entry.handle + ' · ' + roleLabel(entry.role) : '未匹配' }}</strong>
        </li>
      </ul>

      <h3>现有图库</h3>
      <div class="settings__thumbnail-actions">
        <button type="button" class="secondary-button" :disabled="busy || dirty" @click="recognizeLibrary(false)">预览现有图库</button>
        <button v-if="preview" type="button" class="primary-button" :disabled="busy || dirty" @click="recognizeLibrary(true)">应用到现有图库</button>
      </div>
      <div v-if="preview || applied" class="settings__progress-group" role="status">
        <p class="settings__progress">
          {{ applied ? '已应用' : '预览' }}：{{ (applied || preview)?.total }} 张图片，
          {{ (applied || preview)?.matched }} 张匹配，{{ (applied || preview)?.automaticArtists }} 张识别为画师，
          保留 {{ (applied || preview)?.manualKept }} 张手动设置。
        </p>
        <ul v-if="preview?.examples.length" class="artist-settings__results">
          <li v-for="(entry, index) in preview.examples" :key="index">
            <span>{{ entry.name }}</span><strong>@{{ entry.handle }} · {{ roleLabel(entry.role) }}</strong>
          </li>
        </ul>
      </div>
    </template>
    <p v-if="busy" class="settings__progress" role="status">处理中…</p>
    <p v-if="error" class="error" role="alert">{{ error }}</p>
  </div>
</template>

<style scoped>
.artist-settings, .artist-settings__editor { display: grid; gap: 12px; min-width: 0; }
h3 { margin: 8px 0 0; font-size: 15px; }
.artist-settings__editor { border: 0; margin: 0; padding: 0; }
.artist-settings__rule { display: grid; gap: 6px; padding-block: 6px; }
.artist-settings__pattern { min-width: 0; display: grid; gap: 6px; font-size: 12px; }
.artist-settings .folder-input { width: 100%; min-width: 0; box-sizing: border-box; }
.artist-settings__rule-actions { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
.artist-settings__rule-actions select { width: auto; max-width: 100%; }
.artist-settings__icon { display: grid; place-items: center; width: 32px; height: 32px; padding: 0; }
.artist-settings__results { list-style: none; padding: 0; margin: 0; max-height: 220px; overflow: auto; }
.artist-settings__results li { display: flex; flex-wrap: wrap; gap: 4px 12px; padding: 6px 0; font-size: 12px; overflow-wrap: anywhere; }
.artist-settings__results strong { font-weight: 600; }
.artist-settings .error { white-space: pre-wrap; overflow-wrap: anywhere; }
</style>
