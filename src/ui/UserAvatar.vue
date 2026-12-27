<script setup lang="ts">
import { tr } from '../i18n'
import { profile, avatar } from '../prefs'
</script>
<template>
  <img v-if="avatar" class="avatar" :src="avatar" :alt="tr('profilePhoto')" />
  <span v-else class="avatar">{{
    Array.from(profile === '我' ? tr('me') : profile)[0]?.toUpperCase()
  }}</span>
</template>
<style scoped>
img.avatar {
  object-fit: cover;
  border-radius: 50%;
}
</style>
