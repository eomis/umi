<script setup lang="ts">
import { tr } from '../i18n'
import { ref, onMounted, onBeforeUnmount } from 'vue'
import { X } from '@lucide/vue'
import Button from './Button.vue'
defineProps<{ title: string; error?: string }>()
defineEmits<{ close: [] }>()
const dialog = ref<HTMLDialogElement>()
onMounted(() => dialog.value?.showModal())
onBeforeUnmount(() => dialog.value?.close())
</script>
<template>
  <dialog
    class="sheet"
    ref="dialog"
    :aria-label="title"
    @cancel.prevent="$emit('close')"
    @click.self="$emit('close')"
  >
    <header class="dhead line">
      <slot name="heading"
        ><h3 class="grow">{{ title }}</h3></slot
      >
      <Button variant="icon" :aria-label="tr('close')" @click="$emit('close')"
        ><X aria-hidden="true"
      /></Button>
      <slot name="actions" />
    </header>
    <div role="alert" class="error" v-if="error">{{ error }}</div>
    <slot />
  </dialog>
</template>
