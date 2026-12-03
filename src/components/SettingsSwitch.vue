<script setup lang="ts">
import { useId } from 'vue'

withDefaults(
  defineProps<{
    label: string
    description?: string
    badge?: string
    checked: boolean
    disabled?: boolean
  }>(),
  {
    description: '',
    badge: '',
    disabled: false,
  },
)

const emit = defineEmits<{ change: [value: boolean] }>()
const labelId = useId()
const descId = useId()
</script>

<template>
  <div class="settings-switch-row">
    <div class="settings-switch-row__copy">
      <div class="settings-switch-row__title-wrap">
        <span :id="labelId" class="settings-switch-row__title">{{ label }}</span>
        <span v-if="badge" class="settings-switch-row__badge">{{ badge }}</span>
      </div>
      <p v-if="description" :id="descId" class="settings-switch-row__desc">{{ description }}</p>
    </div>
    <button
      type="button"
      class="illu-switch"
      role="switch"
      :aria-checked="checked"
      :aria-labelledby="labelId"
      :aria-describedby="description ? descId : undefined"
      :disabled="disabled"
      @click="emit('change', !checked)"
    />
  </div>
</template>
