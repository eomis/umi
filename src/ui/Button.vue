<script setup lang="ts">
withDefaults(
  defineProps<{ variant?: 'primary' | 'ghost' | 'plain' | 'accent'; type?: 'button' | 'submit' }>(),
  { variant: 'plain', type: 'button' },
)
</script>
<template>
  <button :type="type" :class="variant === 'plain' ? 'btn' : variant"><slot /></button>
</template>
