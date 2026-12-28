<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { desktop } from './native'
import { tr } from './i18n'
import type { Effort, Provider } from './domain'
import { effortLabel } from './providers'
const props = defineProps<{ provider: Provider; disabled?: boolean }>()
const model = defineModel<string>('model', { required: true })
const effort = defineModel<Effort>('effort')
const custom = ref(false),
  loading = ref(false),
  failed = ref(false)
type Catalog = Awaited<ReturnType<typeof desktop.probe>>
const catalog = ref<Catalog>()
let revision = 0
const cli = computed(() => 'path' in props.provider)
const type = computed(() => props.provider.type)
watch(
  () => ('path' in props.provider ? props.provider.path : null),
  async (_, __, onCleanup) => {
    const p = props.provider
    const request = ++revision
    let stale = false
    onCleanup(() => {
      stale = true
    })
    custom.value = false
    catalog.value = undefined
    failed.value = false
    loading.value = 'path' in p
    if (!('path' in p)) return
    try {
      const result = await desktop.probe(p, true)
      if (!stale && request === revision) catalog.value = result
    } catch {
      if (!stale && request === revision) failed.value = true
    } finally {
      if (!stale && request === revision) loading.value = false
    }
  },
  { immediate: true },
)
function refresh(data: Catalog) {
  if (data.models.length) {
    revision++
    loading.value = false
    catalog.value = data
    failed.value = false
  }
}
defineExpose({ refresh })
const models = computed(() => catalog.value?.models ?? [])
// Antigravity sometimes publishes one concrete model ID per effort.
// Keep those IDs intact for invocation and never override them with a conflicting flag.
function variant(id: string) {
  if (type.value !== 'antigravity') return
  const match = /^(.+)-(none|low|medium|high|xhigh|max)$/.exec(id)
  if (match?.[1]) return { base: match[1], level: match[2] as Effort }
}
const options = computed(() => {
  const map = new Map<string, string>()
  for (const id of [...models.value, model.value]) {
    if (!id || (custom.value && !models.value.includes(id))) continue
    const label = variant(id)?.base ?? id
    if (!map.has(label) || id === model.value) map.set(label, id)
  }
  return map
})
const currentVariant = computed(() => (custom.value ? undefined : variant(model.value)))
const levels = computed<Effort[]>(() => {
  const id = model.value.trim()
  switch (type.value) {
    case 'codex':
      return catalog.value?.efforts?.[id] ?? []
    case 'codebuddy':
      return ['minimal', 'low', 'medium', 'high', 'xhigh', 'max']
    case 'claude':
      return /haiku/i.test(id)
        ? []
        : ['low', 'medium', 'high', ...(/opus/i.test(id) ? (['xhigh', 'max'] as const) : [])]
    case 'antigravity': {
      const selected = currentVariant.value
      if (!selected) return ['none', 'low', 'medium', 'high', 'xhigh', 'max']
      return (['none', 'low', 'medium', 'high', 'xhigh', 'max'] as Effort[]).filter(
        (k) => models.value.includes(selected.base + '-' + k) || selected.level === k,
      )
    }
    case 'openai':
      return ['minimal', 'low', 'medium', 'high', 'xhigh']
    default:
      return []
  }
})
const prior = computed(() =>
  effort.value && !levels.value.includes(effort.value) ? effort.value : undefined,
)
function pick(id: string) {
  custom.value = id === '!manual'
  model.value = custom.value ? '' : id
  effort.value = undefined
}
function setLevel(v: string) {
  if (currentVariant.value) {
    model.value = currentVariant.value.base + '-' + v
    effort.value = undefined
  } else effort.value = v ? (v as Effort) : undefined
}
</script>
<template>
  <div
    v-if="cli || levels.length"
    class="model-options"
    :class="{ pair: cli && !custom && (levels.length || prior) }"
  >
    <label v-if="cli"
      >{{ tr('chooseModel') }}
      <select
        :aria-label="tr('chooseModel')"
        :disabled="disabled"
        :value="custom ? '!manual' : model"
        @change="pick(($event.target as HTMLSelectElement).value)"
      >
        <option value="">{{ tr('useCliDefault') }}</option>
        <option v-for="[label, id] in options" :key="label" :value="id">{{ label }}</option>
        <option value="!manual">{{ tr('enterAModelId') }}</option>
      </select></label
    >
    <label v-if="cli && custom"
      >{{ tr('modelName')
      }}<input
        v-model="model"
        @input="effort = undefined"
        required
        maxlength="128"
        :disabled="disabled"
        :placeholder="tr('enterAModelIdAlt')"
    /></label>
    <label v-if="levels.length || prior"
      >{{ tr('reasoningEffort') }}
      <select
        :aria-label="tr('reasoningEffort')"
        :value="currentVariant?.level ?? effort ?? ''"
        :disabled="disabled"
        @change="setLevel(($event.target as HTMLSelectElement).value)"
      >
        <option v-if="!currentVariant" value="">{{ tr('effDefault') }}</option>
        <option v-if="prior" :value="prior">{{ effortLabel(prior) }} · {{ tr('effSaved') }}</option>
        <option v-for="v in levels" :key="v" :value="v">{{ effortLabel(v) }}</option>
      </select></label
    >
    <small v-if="loading" role="status">{{ tr('loadingModels') }}</small>
    <small v-else-if="failed">{{ tr('couldNotLoadModelsUseTheDefault') }}</small>
    <small v-else-if="type === 'codex' && !levels.length">{{ tr('noEffort') }}</small>
    <small v-else-if="!currentVariant && levels.length">{{
      type === 'openai' ? tr('apiEffort') : tr('effortNote')
    }}</small>
  </div>
</template>
<style scoped>
.model-options {
  display: grid;
  gap: 14px;
  min-width: 0;
}
.model-options.pair {
  grid-template-columns: minmax(0, 1.2fr) minmax(0, 1fr);
  align-items: end;
}
.model-options small {
  grid-column: 1/-1;
}
@media (max-width: 480px) {
  .model-options.pair {
    grid-template-columns: 1fr;
  }
}
.model-options label {
  min-width: 0;
}
.model-options small {
  margin-top: -7px;
  line-height: 1.55;
}
</style>
