<script setup lang="ts">
import { workspace } from '../workspace'
import { spaceName } from '../domain'
defineProps<{ id: number | null }>()
const { data } = workspace()
</script>
<template>
  <span class="space" :class="id ? 'c' + ((id - 1) % 4) : 'neutral'"
    ><i />{{ spaceName(data, id) }}</span
  >
</template>
