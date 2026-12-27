<script setup lang="ts">
import { tr, locale } from './i18n'
import { computed, ref } from 'vue'
import {
  Plus,
  Search,
  Pencil,
  ChevronDown,
  ArrowUpRight,
  Trash2,
  BookOpen,
  History,
  UserRound,
  Handshake,
} from '@lucide/vue'
import type { Memory, Pattern } from './domain'
import { workspace } from './workspace'
const { data, change, writing, error } = workspace()
const emit = defineEmits<{ edit: [memory?: Memory]; origin: [id: number] }>()
const filter = ref<'saved' | 'observing'>('saved')
const query = ref('')
const category = ref('all')
const selected = ref<Pattern>()
const categories = { user: tr('preferences'), memory: tr('workingAgreements') }
const usage = { always: tr('always'), relevant: tr('whenRelevant'), paused: tr('paused') }
const rank = { always: 0, relevant: 1, paused: 2 }
const matches = (m: Memory | Pattern) =>
  (category.value === 'all' || category.value === m.category) &&
  m.body.toLowerCase().includes(query.value.trim().toLowerCase())
const saved = computed(() =>
  data.value.memories.filter(matches).sort((a, b) => rank[a.usage] - rank[b.usage]),
)
const observing = computed(() => data.value.patterns.filter(matches))
const timeline = computed(() => new Map(data.value.messages.map((m) => [m.id, m])))
function evidence(m: Memory | Pattern) {
  const ids = m.evidence?.length ? m.evidence : 'message' in m && m.message ? [m.message] : []
  return ids.map((id) => timeline.value.get(id)).filter((m) => !!m)
}
async function dismiss(p: Pattern) {
  if (selected.value?.id !== p.id) {
    selected.value = p
    return
  }
  if ((await change({ kind: 'dismissPattern', id: p.id })) !== undefined) selected.value = undefined
}
function date(utc: number) {
  return new Date(utc * 1000).toLocaleDateString(locale.value, {
    year: 'numeric',
    month: 'short',
    day: 'numeric',
  })
}
function resetFilters() {
  query.value = ''
  category.value = 'all'
}
</script>
<template>
  <header class="pref-title line">
    <h2 class="grow">{{ tr('memory') }}</h2>
    <button class="primary" @click="emit('edit')"><Plus :size="16" />{{ tr('addMemory') }}</button>
  </header>
  <div class="pref-feature line">
    <div class="grow">
      <b>{{ tr('learnFromChat') }}</b>
      <small>{{
        data.learning
          ? tr('saveExplicitPreferencesAndWatchForPatterns')
          : tr('learningIsOffSavedMemoriesRemainAvailable')
      }}</small>
    </div>
    <button
      role="switch"
      :aria-label="tr('learnFromChat')"
      :aria-checked="data.learning"
      :class="['switch', { on: data.learning }]"
      :disabled="writing"
      @click="change({ kind: 'learning', enabled: !data.learning })"
    >
      <i />
    </button>
  </div>
  <div class="pref-tabs line">
    <button :aria-pressed="filter === 'saved'" @click="filter = 'saved'">
      {{ tr('saved') }} <span>{{ data.memories.length }}</span>
    </button>
    <button :aria-pressed="filter === 'observing'" @click="filter = 'observing'">
      {{ tr('observations') }} <span>{{ data.patterns.length }}</span>
    </button>
    <span class="grow" />
  </div>
  <div
    class="line pref-filters"
    v-if="data.memories.length || data.patterns.length || query || category !== 'all'"
  >
    <label class="grow line"
      ><Search :size="16" /><input
        type="search"
        :aria-label="tr('searchMemories')"
        :placeholder="tr('searchMemories')"
        v-model="query"
    /></label>
    <select v-model="category" :aria-label="tr('filterCategory')">
      <option value="all">{{ tr('allCategories') }}</option>
      <option v-for="(name, key) in categories" :key="key" :value="key">{{ name }}</option>
    </select>
  </div>
  <p class="pref-note" v-if="filter === 'observing'">
    {{ tr('aPatternBecomesAMemoryAfterThree') }}
  </p>
  <div v-if="(filter === 'saved' ? saved : observing).length" class="pref-group">
    <div
      class="setting memory-entry"
      v-for="m in filter === 'saved' ? saved : observing"
      :key="filter + m.id"
    >
      <div class="line">
        <div class="grow">
          <b>{{ m.body }}</b>
        </div>
        <template v-if="'usage' in m">
          <small class="usage" :class="m.usage">{{ usage[m.usage] }}</small>
          <button class="icon" :aria-label="tr('editMemory')" @click="emit('edit', m)">
            <Pencil :size="15" />
          </button>
        </template>
        <template v-else>
          <span class="progress-days">{{ m.evidence.length }} {{ tr('3Days') }}</span>
          <button v-if="selected?.id === m.id" class="ghost" @click="selected = undefined">
            {{ tr('cancel') }}
          </button>
          <button
            :class="selected?.id === m.id ? 'ghost danger' : 'icon'"
            :disabled="writing"
            :aria-label="selected?.id === m.id ? tr('confirmClearing') : tr('clearObservation')"
            @click="dismiss(m)"
          >
            <template v-if="selected?.id === m.id">{{ tr('confirmClearing') }}</template><Trash2
              v-else
              :size="16"
            />
          </button>
        </template>
      </div>
      <div class="mem-meta line">
        <component :is="m.category === 'user' ? UserRound : Handshake" :size="14" />{{
          categories[m.category]
        }}<span>·</span>
        <span v-if="!evidence(m).length">{{ tr('addedManually') }}</span>
        <details v-else>
          <summary>
            {{ m.evidence?.length && 'usage' in m ? tr('learned') : '' }}{{ evidence(m).length }}
            {{ tr('sources') }}<ChevronDown :size="13" />
          </summary>
          <button
            class="evidence"
            v-for="msg in evidence(m)"
            :key="msg.id"
            @click="emit('origin', msg.id)"
          >
            <time>{{ date(msg.created) }}</time><span class="grow ell">{{ msg.body }}</span
            ><ArrowUpRight :size="15" />
          </button>
        </details>
      </div>
    </div>
  </div>
  <div class="pref-empty" v-else-if="query || category !== 'all'">
    <Search :size="21" /><b>{{ tr('noMatchingRecords') }}</b
    ><button class="link" @click="resetFilters">{{ tr('clearFilters') }}</button>
  </div>
  <div class="pref-empty" v-else-if="filter === 'saved'">
    <BookOpen :size="23" /><b>{{ tr('noSavedMemories') }}</b
    ><span>{{ tr('tryAddingAPreferenceLikeKeepWednesday') }}</span>
  </div>
  <div class="pref-empty" v-else>
    <History :size="23" /><b>{{ tr('noObservationsYet') }}</b
    ><span>{{ tr('patternsFromYourMainChatAppearHere') }}</span>
  </div>
  <small class="danger" v-if="error" role="alert">{{ error }}</small>
</template>
