<script setup lang="ts">
import { useId } from 'vue'

withDefaults(defineProps<{
  label: string
  value: boolean
  offLabel?: string
  onLabel?: string
}>(), {
  offLabel: '关闭',
  onLabel: '开启',
})

const emit = defineEmits<{ change: [value: boolean] }>()
const labelId = useId()
</script>

<template>
  <div class="settings__segmented-row">
    <span :id="labelId" class="settings__segmented-label">{{ label }}</span>
    <div class="settings__segmented-control" role="group" :aria-labelledby="labelId">
      <button type="button" :class="{ 'is-active': !value }" :aria-pressed="!value" @click="value && emit('change', false)">
        {{ offLabel }}
      </button>
      <button type="button" :class="{ 'is-active': value }" :aria-pressed="value" @click="!value && emit('change', true)">
        {{ onLabel }}
      </button>
    </div>
  </div>
</template>
