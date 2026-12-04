<script setup lang="ts">
import AllApplication from '@icon-park/vue-next/es/icons/AllApplication'
import Delete from '@icon-park/vue-next/es/icons/Delete'
import Edit from '@icon-park/vue-next/es/icons/Edit'
import Filter from '@icon-park/vue-next/es/icons/Filter'
import FolderClose from '@icon-park/vue-next/es/icons/FolderClose'
import FolderFocusOne from '@icon-park/vue-next/es/icons/FolderFocusOne'
import FolderOne from '@icon-park/vue-next/es/icons/FolderOne'
import FolderOpen from '@icon-park/vue-next/es/icons/FolderOpen'
import FolderPlus from '@icon-park/vue-next/es/icons/FolderPlus'
import Like from '@icon-park/vue-next/es/icons/Like'
import Peoples from '@icon-park/vue-next/es/icons/Peoples'
import SettingTwo from '@icon-park/vue-next/es/icons/SettingTwo'
import ShuffleOne from '@icon-park/vue-next/es/icons/ShuffleOne'
import Star from '@icon-park/vue-next/es/icons/Star'
import Tag from '@icon-park/vue-next/es/icons/Tag'
import WaterfallsV from '@icon-park/vue-next/es/icons/WaterfallsV'
import type { ViewMode } from '../types/app-state'

type FolderTreeItem = {
  id: number
  depth: number
  hasChildren: boolean
  isExpanded: boolean
  name: string
}

type FolderContextMenu =
  | { kind: 'space'; x: number; y: number }
  | { kind: 'folder'; folderId: number; x: number; y: number }
  | null

type FolderDraft = {
  parentId: number | null
  x: number
  y: number
}

defineProps<{
  visible: boolean
  sidebarPinned: boolean
  viewMode: ViewMode
  settingsOpen: boolean
  activeUserFolderId: number | 'all' | 'random' | 'favorites' | 'unclassified' | 'trash' | null
  activeArtistId: number | null
  artistReturnTarget?: 'directory' | 'favorite_artists' | 'gallery'
  favoriteArtistsGalleryActive: boolean
  artistDirectoryCount: number
  favoriteArtistCount: number
  tagManagerOpen: boolean
  folderTree: FolderTreeItem[]
  imageDragActive: boolean
  folderDragOverId: number | null
  draggedFolderId: number | null
  renamingUserFolderId: number | null
  renamingUserFolderName: string
  folderContextMenu: FolderContextMenu
  contextMenuStyle: Record<string, string | undefined>
  folderDraft: FolderDraft | null
  folderDraftStyle: Record<string, string | undefined>
  newFolderName: string
  handlers: Record<string, (...args: any[]) => any>
}>()
</script>

<template>
  <Transition name="sidebar-slide-left">
    <aside
      v-if="visible"
      class="sidebar"
      :class="{ 'is-pinned': sidebarPinned, 'is-image-dragging': imageDragActive }"
      @mouseleave="handlers.closeHover($event)"
    >
      <div class="sidebar__body">
        <div class="sidebar-gallery-section__title">
          <WaterfallsV class="sidebar__section-icon" theme="outline" :size="14" :stroke-width="3" :fill="['currentColor']" />
          <span class="sidebar__section-label">瀑布流</span>
        </div>

        <button
          class="sidebar__nav-button"
          type="button"
          :class="{ 'is-active': viewMode === 'gallery' && activeUserFolderId === 'all' }"
          @click="handlers.showAllImages()"
        >
          <span class="sidebar__nav-content">
            <AllApplication class="sidebar__nav-icon" theme="outline" :size="15" :stroke-width="3" :fill="['currentColor']" />
            <span class="sidebar__nav-label">全部</span>
          </span>
        </button>

        <button
          class="sidebar__nav-button"
          type="button"
          :class="{ 'is-active': viewMode === 'gallery' && activeUserFolderId === 'random' }"
          @click="handlers.showRandomImages()"
        >
          <span class="sidebar__nav-content">
            <ShuffleOne class="sidebar__nav-icon" theme="outline" :size="15" :stroke-width="3" :fill="['currentColor']" />
            <span class="sidebar__nav-label">随机</span>
          </span>
        </button>

        <button
          class="sidebar__nav-button"
          type="button"
          :class="{ 'is-active': viewMode === 'gallery' && activeUserFolderId === 'favorites' }"
          @click="handlers.showFavoriteImages()"
        >
          <span class="sidebar__nav-content">
            <Like class="sidebar__nav-icon" theme="outline" :size="15" :stroke-width="3" :fill="['currentColor']" />
            <span class="sidebar__nav-label">我喜爱的</span>
          </span>
        </button>

        <button
          class="sidebar__nav-button"
          type="button"
          :class="{ 'is-active': viewMode === 'gallery' && activeUserFolderId === 'unclassified' }"
          @click="handlers.showUnclassifiedImages()"
        >
          <span class="sidebar__nav-content">
            <FolderOne class="sidebar__nav-icon" theme="outline" :size="15" :stroke-width="3" :fill="['currentColor']" />
            <span class="sidebar__nav-label">待分类</span>
          </span>
        </button>

        <button
          class="sidebar__nav-button"
          type="button"
          :class="{ 'is-active': viewMode === 'gallery' && activeUserFolderId === 'trash' }"
          @click="handlers.showTrashImages()"
        >
          <span class="sidebar__nav-content">
            <Delete class="sidebar__nav-icon" theme="outline" :size="15" :stroke-width="3" :fill="['currentColor']" />
            <span class="sidebar__nav-label">回收站</span>
          </span>
        </button>

        <div class="sidebar-gallery-section__title">
          <Peoples class="sidebar__section-icon" theme="outline" :size="14" :stroke-width="3" :fill="['currentColor']" />
          <span class="sidebar__section-label">画师</span>
        </div>

        <button
          class="sidebar__nav-button"
          type="button"
          :class="{ 'is-active': viewMode === 'artists' || (viewMode === 'gallery' && activeArtistId !== null && artistReturnTarget !== 'favorite_artists') }"
          @click="handlers.showArtistsDirectory()"
        >
          <span class="sidebar__nav-content">
            <Peoples class="sidebar__nav-icon" theme="outline" :size="15" :stroke-width="3" :fill="['currentColor']" />
            <span class="sidebar__nav-label">画师列表</span>
            <span v-if="artistDirectoryCount > 0" class="sidebar__nav-badge">{{ artistDirectoryCount }}</span>
          </span>
        </button>

        <button
          class="sidebar__nav-button"
          type="button"
          :class="{ 'is-active': viewMode === 'gallery' && (favoriteArtistsGalleryActive || (activeArtistId !== null && artistReturnTarget === 'favorite_artists')) }"
          @click="handlers.showFavoriteArtistsGallery()"
        >
          <span class="sidebar__nav-content">
            <Star class="sidebar__nav-icon" theme="outline" :size="15" :stroke-width="3" :fill="['currentColor']" />
            <span class="sidebar__nav-label">收藏画师</span>
            <span v-if="favoriteArtistCount > 0" class="sidebar__nav-badge">{{ favoriteArtistCount }}</span>
          </span>
        </button>

        <div class="sidebar-tag-manager">
          <div class="sidebar-tag-manager__title">
            <Tag class="sidebar__section-icon" theme="outline" :size="14" :stroke-width="3" :fill="['currentColor']" />
            <span class="sidebar__section-label">标签</span>
          </div>
          <button
            class="sidebar__nav-button"
            type="button"
            :class="{ 'is-active': tagManagerOpen }"
            @click="handlers.openTagManager()"
          >
            <span class="sidebar__nav-content">
              <Tag class="sidebar__nav-icon" theme="outline" :size="15" :stroke-width="3" :fill="['currentColor']" />
              <span class="sidebar__nav-label">标签管理</span>
            </span>
          </button>
        </div>

        <div class="folder-section" @contextmenu="handlers.openFolderSectionMenu($event)">
          <div class="folder-section__title">
            <FolderFocusOne class="sidebar__section-icon" theme="outline" :size="14" :stroke-width="3" :fill="['currentColor']" />
            <span class="sidebar__section-label">文件夹</span>
          </div>
          <div class="folder-tree">
            <div
              v-for="folder in folderTree"
              :key="folder.id"
              class="folder-tree__row"
              :data-sidebar-folder-id="folder.id"
              :data-folder-id="folder.id"
              :class="{
                'is-active': activeUserFolderId === folder.id,
                'is-parent-folder': folder.hasChildren,
                'is-drag-over': folderDragOverId === folder.id,
                'is-dragging': draggedFolderId === folder.id,
              }"
              :style="{ paddingLeft: `${8 + folder.depth * 16}px` }"
              @contextmenu="handlers.openFolderMenu(folder.id, $event)"
              @pointerdown="handlers.startFolderPointer(folder.id, $event)"
              @click="handlers.onUserFolderRowClick(folder)"
              @dblclick.stop="handlers.startUserFolderRename(folder.id)"
            >
              <div class="folder-tree__content">
                <component
                  :is="
                    folder.hasChildren
                      ? folder.isExpanded
                        ? FolderOpen
                        : FolderClose
                      : viewMode === 'gallery' && activeUserFolderId === folder.id
                        ? FolderOpen
                        : FolderClose
                  "
                  class="folder-tree__folder-icon"
                  theme="outline"
                  :size="16"
                  :stroke-width="3"
                  :fill="['currentColor']"
                  aria-hidden="true"
                />
                <button
                  v-if="renamingUserFolderId !== folder.id"
                  class="folder-tree__item"
                  type="button"
                >
                  <span class="folder-tree__item-label">{{ folder.name }}</span>
                </button>
                <input
                  v-else
                  :data-user-folder-rename-id="folder.id"
                  class="folder-tree__rename-input"
                  type="text"
                  :value="renamingUserFolderName"
                  autocomplete="off"
                  @pointerdown.stop
                  @click.stop
                  @input="handlers.setRenamingUserFolderName(($event.target as HTMLInputElement).value)"
                  @keydown.enter="handlers.onUserFolderRenameEnter($event)"
                  @keydown.esc.prevent="handlers.cancelUserFolderRename()"
                  @blur="handlers.commitUserFolderRename()"
                  @compositionstart="handlers.startComposingUserFolderRename()"
                  @compositionend="handlers.endComposingUserFolderRename()"
                />
              </div>
            </div>
          </div>
        </div>
      </div>

      <button
        class="sidebar__settings-button"
        type="button"
        :class="{ 'is-active': settingsOpen }"
        aria-label="设置"
        title="设置"
        @click="handlers.openSettings()"
      >
        <SettingTwo
          class="sidebar__settings-icon"
          theme="outline"
          :size="18"
          :stroke-width="3"
          :fill="['currentColor']"
          aria-hidden="true"
        />
      </button>

      <div
        v-if="folderContextMenu"
        class="context-menu left-sidebar__context-menu"
        :style="contextMenuStyle"
        @click.stop
        @contextmenu.prevent
      >
        <template v-if="folderContextMenu.kind === 'space'">
          <button type="button" @click="handlers.openCreateFolderDraft(null, folderContextMenu.x, folderContextMenu.y)">
            <FolderPlus class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
            <span>新建文件夹</span>
          </button>
        </template>
        <template v-else>
          <button
            type="button"
            @click="handlers.openCreateFolderDraft(folderContextMenu.folderId, folderContextMenu.x, folderContextMenu.y)"
          >
            <FolderPlus class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
            <span>新建子文件夹</span>
          </button>
          <button type="button" @click="handlers.startUserFolderRename(folderContextMenu.folderId)">
            <Edit class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
            <span>重命名</span>
          </button>
          <button
            v-if="handlers.canEditFolderRule(folderContextMenu.folderId)"
            type="button"
            @click="handlers.openFolderRuleEditor(folderContextMenu.folderId)"
          >
            <Filter class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
            <span>编辑规则</span>
          </button>
          <div class="context-menu__divider" aria-hidden="true" />
          <button class="is-danger" type="button" @click="handlers.deleteUserFolder(folderContextMenu.folderId)">
            <Delete class="context-menu__icon" theme="outline" :size="16" :stroke-width="3" :fill="['currentColor']" aria-hidden="true" />
            <span>删除文件夹</span>
          </button>
        </template>
      </div>

      <form
        v-if="folderDraft"
        class="folder-name-popover"
        :style="folderDraftStyle"
        @submit.prevent="handlers.commitFolderDraft()"
        @click.stop
        @contextmenu.prevent
      >
        <input
          data-folder-draft-input
          :value="newFolderName"
          type="text"
          placeholder="输入文件夹名称"
          autocomplete="off"
          @input="handlers.setNewFolderName(($event.target as HTMLInputElement).value)"
          @keydown.enter.prevent="handlers.commitFolderDraft()"
          @keydown.esc.prevent="handlers.closeCreateFolderDraft()"
          @compositionstart="handlers.setComposingFolderName(true)"
          @compositionend="handlers.setComposingFolderName(false)"
        />
      </form>
    </aside>
  </Transition>
</template>
