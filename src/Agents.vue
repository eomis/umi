<script setup lang="ts">
import { tr } from './i18n'
import UmiMark from './ui/UmiMark.vue'
import { computed, ref } from 'vue'
import { Pencil, Plus, Boxes } from '@lucide/vue'
import Dialog from './ui/Dialog.vue'
import ToolsSettings from './ToolsSettings.vue'
import ModelFields from './ModelFields.vue'
import { type Provider, type Effort, type Worker } from './domain'
import { workers, sources, example } from './prefs'
import { availableSources, sameConnection, providerLabel, providerSummary } from './providers'
import { workspace } from './workspace'
defineEmits<{ connect: [] }>()
const { tools, source } = workspace()
const choices = computed(() => availableSources(sources.value, tools.value))
const available = (w: Worker) => choices.value.some((p) => sameConnection(p, w.provider))
const editor = ref(false),
  index = ref(-1),
  name = ref(''),
  prompt = ref(''),
  enabled = ref(true),
  automatic = ref(false),
  resume = ref(false),
  provider = ref(-1),
  confirming = ref(false)
const invalid = computed(() => {
  const s = name.value.trim()
  if (!s) return ''
  if (!/^[\p{L}\p{N}_-]{1,32}$/u.test(s)) return tr('useUpTo32LettersDigitsUnderscores')
  if (s.toLowerCase() === 'umi' || workers.value.some((w, i) => i !== index.value && w.name === s))
    return tr('nameAlreadyInUse')
  return ''
})
const model = ref('')
const effort = ref<Effort>()
const selected = computed(() => choices.value[provider.value])
function loadModel(p?: Provider) {
  model.value = p?.model ?? ''
  effort.value = p && p.type !== 'ollama' ? p.effort : undefined
}
function edit(i: number) {
  const w = workers.value[i]
  name.value = w?.name ?? ''
  prompt.value = w?.prompt ?? ''
  enabled.value = w?.enabled ?? true
  automatic.value = w?.automatic ?? false
  resume.value = w?.resume ?? false
  provider.value = choices.value.findIndex((p) => sameConnection(p, w?.provider ?? source.value))
  if (!w && provider.value === -1 && choices.value.length) provider.value = 0
  loadModel(w?.provider ?? selected.value)
  index.value = i
  confirming.value = false
  editor.value = true
}
function submit() {
  const p = choices.value[provider.value]
  if (!p || !name.value.trim() || !prompt.value.trim() || invalid.value || example) return
  const agent = {
    name: name.value.trim(),
    prompt: prompt.value.trim(),
    provider:
      'path' in p
        ? { ...p, model: model.value.trim() || undefined, effort: effort.value }
        : p.type === 'openai'
          ? { ...p, effort: effort.value }
          : p,
    enabled: enabled.value,
    automatic: automatic.value,
    resume: resume.value,
  }
  if (index.value < 0) workers.value.push(agent)
  else workers.value[index.value] = agent
  editor.value = false
}
function remove() {
  if (!confirming.value) {
    confirming.value = true
    return
  }
  workers.value.splice(index.value, 1)
  editor.value = false
}
</script>
<template>
  <header class="pref-title line">
    <h2 class="grow">Agents</h2>
    <button class="primary" v-if="!example && choices.length" @click="edit(-1)">
      <Plus :size="16" />{{ tr('newAgent') }}
    </button>
  </header>
  <div class="pref-feature line">
    <UmiMark />
    <div class="grow">
      <b>{{ tr('personalAssistant') }}</b><small>{{ providerSummary(source) }}</small>
    </div>
    <button v-if="!example" class="btn" @click="$emit('connect')">
      {{ tr('manageConnections') }}
    </button>
  </div>
  <h3 class="pref-section">{{ tr('agents') }}</h3>
  <p class="pref-note">{{ tr('mentionAnAgentInChatOrA') }}</p>
  <div v-if="workers.length" class="pref-group">
    <div v-for="(w, i) in workers" :key="w.name" class="line setting">
      <span class="pref-icon">{{ Array.from(w.name)[0] }}</span>
      <div class="grow">
        <b>{{ w.name }}</b><small>{{ providerSummary(w.provider) }}</small>
        <small class="ell">{{ w.prompt }}</small>
        <small v-if="!available(w)" class="danger">{{
          tr('connectionUnavailableChooseAnother')
        }}</small>
      </div>
      <button class="icon" :aria-label="tr('edit') + w.name" @click="edit(i)">
        <Pencil :size="15" />
      </button>
      <button
        role="switch"
        class="switch"
        :aria-label="w.name"
        :aria-checked="w.enabled && available(w)"
        :class="{ on: w.enabled && available(w) }"
        :disabled="!available(w)"
        @click="w.enabled = !w.enabled"
      >
        <i />
      </button>
    </div>
  </div>
  <div v-else class="pref-empty">
    <Boxes :size="24" /><b>{{ tr('noAgentsYet') }}</b>
    <span v-if="choices.length">{{ tr('chooseARoleAndModelWhenCreating') }}</span>
    <button class="btn" v-else-if="!example" @click="$emit('connect')">
      {{ tr('addAConnectionFirst') }}
    </button>
  </div>
  <small class="notice" v-if="example">{{ tr('theDemoRunsWithoutModelsOrAgents') }}</small>
  <small class="notice" v-else-if="!source">{{ tr('connectAModelToDelegateWork') }}</small>
  <div v-if="!example" class="pref-section line">
    <h3 class="grow">{{ tr('taskTools') }}</h3>
    <ToolsSettings />
  </div>
  <p v-if="!example" class="pref-note">{{ tr('toolIntro') }}</p>
  <Dialog
    v-if="editor"
    :title="index < 0 ? tr('newAgent') : tr('editAgent')"
    @close="editor = false"
  >
    <form @submit.prevent="submit">
      <div class="dbody">
        <label
          >{{ tr('name')
          }}<input
            required
            autofocus
            maxlength="32"
            v-model="name"
            :aria-invalid="!!invalid"
            :aria-describedby="invalid ? 'agent-error' : undefined"
            :placeholder="tr('researcher')"
        /></label>
        <small id="agent-error" v-if="invalid" class="danger">{{ invalid }}</small>
        <label
          >{{ tr('role')
          }}<textarea
            required
            rows="3"
            maxlength="1000"
            :placeholder="tr('summarizeInterviewsAndDistinguishEvidenceFromInference')"
            v-model="prompt"
          />
        </label>
        <label
          >{{ tr('connection')
          }}<select
            :aria-label="tr('connection')"
            v-model="provider"
            @change="loadModel(choices[Number(($event.target as HTMLSelectElement).value)])"
          >
            <option :value="-1" disabled>{{ tr('chooseAConnection') }}</option>
            <option v-for="(p, i) in choices" :key="i" :value="i">{{ providerLabel(p) }}</option>
          </select></label
        >
        <ModelFields
          v-if="selected"
          :key="provider"
          :provider="selected"
          v-model:model="model"
          v-model:effort="effort"
        />
        <small v-if="!choices.length">{{ tr('addAServiceOrDetectACompatible') }}</small>
        <div class="permissions">
          <label class="check"
            ><input type="checkbox" v-model="enabled" />{{ tr('enableAgent') }}</label
          >
          <label class="check"
            ><input type="checkbox" v-model="automatic" />{{
              tr('letUmiDelegateWritingTasksAutomatically')
            }}</label
          >
          <small>{{ tr('delegationSharesYourRequestTheTaskSummary') }}</small>
          <label class="check"
            ><input type="checkbox" v-model="resume" />{{
              tr('shareTheLastAgentOutputForThis')
            }}</label
          >
          <small v-if="resume">{{ tr('upTo8000CharactersPossiblyFrom') }}</small>
        </div>
      </div>
      <footer class="dfoot">
        <button class="ghost danger" type="button" v-if="index >= 0" @click="remove">
          {{ confirming ? tr('confirmDeletion') : tr('delete') }}</button><span class="grow" />
        <button type="button" class="btn" @click="editor = false">{{ tr('cancel') }}</button><button
          type="submit"
          class="primary"
          :disabled="!!invalid || !name.trim() || !prompt.trim() || !choices[provider]"
        >
          {{ tr('save') }}
        </button>
      </footer>
    </form></Dialog
  >
</template>
<style scoped>
.permissions {
  padding-top: 16px;
  border-top: 1px solid var(--line);
  display: grid;
  gap: 12px;
}
.permissions small {
  line-height: 1.55;
  margin: -6px 0 0 24px;
}
</style>
