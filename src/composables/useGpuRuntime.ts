import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import { computed, ref } from 'vue'

export type GpuRuntimeStatus = {
  busy: boolean
  kind: string
  message: string
  source?: string | null
  python?: string | null
  downloadBytes: number
  downloadedBytes: number
  diskBytes: number
}

export function useGpuRuntime(enableGpu: () => void) {
  const gpuRuntimeStatus = ref<GpuRuntimeStatus | null>(null)
  const gpuRuntimeError = ref('')
  const gpuRuntimeBusy = ref(false)
  const gpuRuntimeCancelling = ref(false)
  const gpuRuntimeInstalling = computed(() =>
    gpuRuntimeBusy.value && ['preparing', 'downloading', 'extracting', 'verifying']
      .includes(gpuRuntimeStatus.value?.kind ?? ''),
  )

  async function refreshGpuRuntimeStatus() {
    gpuRuntimeStatus.value = await invoke<GpuRuntimeStatus>('gpu_runtime_status_command')
    return gpuRuntimeStatus.value
  }

  async function startGpuRuntime(action: 'probe' | 'install', pickPython = false) {
    if (gpuRuntimeBusy.value) return
    gpuRuntimeBusy.value = true
    gpuRuntimeError.value = ''
    try {
      let python: string | null = null
      if (pickPython) {
        const path = await open({ title: '选择 GPU 环境的 python.exe', filters: [{ name: 'Python', extensions: ['exe'] }] })
        if (typeof path !== 'string') return
        python = path
      }
      await invoke('start_gpu_runtime_command', { action, python })
      let status = await refreshGpuRuntimeStatus()
      while (status.busy) {
        await new Promise<void>(resolve => window.setTimeout(resolve, 250))
        status = await refreshGpuRuntimeStatus()
      }
      if (status.kind === 'ready') enableGpu()
    } catch (error) {
      gpuRuntimeError.value = String(error)
    } finally {
      gpuRuntimeBusy.value = false
      gpuRuntimeCancelling.value = false
    }
  }

  async function cancelGpuRuntime() {
    if (gpuRuntimeCancelling.value) return
    gpuRuntimeCancelling.value = true
    try {
      await invoke('cancel_gpu_runtime_install_command')
    } catch (error) {
      gpuRuntimeError.value = String(error)
      gpuRuntimeCancelling.value = false
    }
  }

  return {
    gpuRuntimeStatus, gpuRuntimeError, gpuRuntimeBusy, gpuRuntimeInstalling, gpuRuntimeCancelling,
    refreshGpuRuntimeStatus, startGpuRuntime, cancelGpuRuntime,
  }
}
