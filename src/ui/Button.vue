<script setup lang="ts">
// Adapted from shadcn-vue's New York Button. See public/shadcn-vue-LICENSE.txt.
import { Primitive } from 'reka-ui'
import type { HTMLAttributes } from 'vue'
import { cn } from '@/lib/utils'
import { buttonVariants, type ButtonVariant } from './buttonVariants'

const props = withDefaults(
  defineProps<{
    variant?: ButtonVariant
    type?: 'button' | 'submit' | 'reset'
    class?: HTMLAttributes['class']
  }>(),
  { variant: 'plain', type: 'button' },
)
</script>
<template>
  <Primitive
    as="button"
    :type="type"
    data-slot="button"
    :data-variant="variant"
    :class="cn(buttonVariants({ variant }), props.class)"
  >
    <slot />
  </Primitive>
</template>
