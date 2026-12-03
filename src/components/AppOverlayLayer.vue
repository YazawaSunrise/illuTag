<script setup lang="ts">
import AllApplication from '@icon-park/vue-next/es/icons/AllApplication'
import Clipboard from '@icon-park/vue-next/es/icons/Clipboard'
import Copy from '@icon-park/vue-next/es/icons/Copy'
import Delete from '@icon-park/vue-next/es/icons/Delete'
import Export from '@icon-park/vue-next/es/icons/Export'
import Eyes from '@icon-park/vue-next/es/icons/Eyes'
import FlipHorizontally from '@icon-park/vue-next/es/icons/FlipHorizontally'
import FlipVertically from '@icon-park/vue-next/es/icons/FlipVertically'
import FolderPlus from '@icon-park/vue-next/es/icons/FolderPlus'

type ReferenceBoardCanvasMenu =
  | { kind: 'item'; itemId: number; x: number; y: number }
  | { kind: 'canvas'; x: number; y: number; worldX: number; worldY: number }
  | null

type DragState = {
  imageId: string
  thumbnailUrl: string
  x: number
  y: number
  overBoardId: number | null
  overRightSidebar: boolean
}

defineProps<{
  referenceBoardCanvasMenu: ReferenceBoardCanvasMenu
  referenceBoardCanvasMenuStyle: Record<string, string | undefined>
  referenceBoardSidebarsDisabled: boolean
  isCopying: boolean
  dragState: DragState | null
  handlers: Record<string, (...args: any[]) => any>
}>()
</script>

<template>
  <div
    v-if="referenceBoardCanvasMenu"
    class="context-menu"
    :style="referenceBoardCanvasMenuStyle"
    @click.stop
    @contextmenu.prevent
  >
    <template v-if="referenceBoardCanvasMenu.kind === 'item'">
      <button
        type="button"
        :disabled="isCopying"
        @click="handlers.copyReferenceBoardItemToClipboard(referenceBoardCanvasMenu.itemId)"
      >
        <Copy class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
        <span>复制</span>
      </button>
      <button
        v-if="handlers.canImportReferenceBoardItemToLibrary(referenceBoardCanvasMenu.itemId)"
        type="button"
        @click="handlers.importSelectedReferenceItemToLibrary(referenceBoardCanvasMenu.itemId)"
      >
        <FolderPlus class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
        <span>加入图库</span>
      </button>
      <button type="button" @click="handlers.exportReferenceBoardItem(referenceBoardCanvasMenu.itemId)">
        <Export class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
        <span>导出到本地</span>
      </button>
      <button type="button" @click="handlers.flipReferenceBoardItemHorizontal(referenceBoardCanvasMenu.itemId)">
        <FlipHorizontally class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
        <span>水平翻转</span>
      </button>
      <button type="button" @click="handlers.flipReferenceBoardItemVertical(referenceBoardCanvasMenu.itemId)">
        <FlipVertically class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
        <span>垂直翻转</span>
      </button>
      <div class="context-menu__divider" aria-hidden="true" />
      <button class="is-danger" type="button" @click="handlers.removeReferenceBoardItem(referenceBoardCanvasMenu.itemId)">
        <Delete class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
        <span>删除</span>
      </button>
    </template>
    <template v-else>
      <button type="button" @click="handlers.pasteReferenceBoardContent(referenceBoardCanvasMenu.worldX, referenceBoardCanvasMenu.worldY)">
        <Clipboard class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
        <span>粘贴</span>
      </button>
      <button type="button" @click="handlers.autoArrangeActiveReferenceBoard()">
        <AllApplication class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
        <span>自动排列图片</span>
      </button>
    </template>
    <div class="context-menu__divider" aria-hidden="true" />
    <button type="button" @click="handlers.toggleReferenceBoardSidebarsDisabled()">
      <Eyes class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
      <span>{{ referenceBoardSidebarsDisabled ? '启用侧栏' : '禁用侧栏' }}</span>
    </button>
  </div>

  <template v-if="dragState">
    <div class="image-drag-preview" :style="{ left: `${dragState.x}px`, top: `${dragState.y}px` }">
      <img :src="dragState.thumbnailUrl" alt="" draggable="false" />
      <span v-if="dragState.overBoardId !== null" class="image-drag-preview__copy-icon">+</span>
    </div>
  </template>
</template>
