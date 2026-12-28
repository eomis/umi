<script setup lang="ts">
import { tr, locale, language, label as localize } from './i18n'
import UserAvatar from './ui/UserAvatar.vue'
import UmiMark from './ui/UmiMark.vue'
import { ref, computed, watch, reactive } from 'vue'
import {
  Boxes,
  Check,
  RefreshCw,
  Terminal,
  Server,
  Pencil,
  Trash2,
  Plus,
  ChevronRight,
  ShieldCheck,
  Fingerprint,
} from '@lucide/vue'
import {
  type MemoryUsage,
  type MemoryCategory,
  type Memory,
  type Provider,
  type SettingsPage,
  type Tool,
  type Effort,
} from './domain'
import { workspace } from './workspace'
import { desktop, type QuotaWindow } from './native'
import ModelFields from './ModelFields.vue'
import {
  matches,
  sameConnection,
  providerSummary,
  cliProvider,
  toolNames,
  effortLabel,
} from './providers'
import ModelHistory from './ModelHistory.vue'
import MemorySettings from './MemorySettings.vue'
import DataSettings from './DataSettings.vue'
import Agents from './Agents.vue'
import { localFiles, profile, avatar, sources, workers, example } from './prefs'
import Dialog from './ui/Dialog.vue'
defineProps<{ page: SettingsPage }>()
const emit = defineEmits<{ selected: []; navigate: [page: SettingsPage]; origin: [id: number] }>()
const { data, tools, source, disconnected, scanning, scan, error, change, writing } = workspace()
function remember(p: Provider) {
  if (sources.value.some((x) => matches(x, p))) return
  sources.value = [...sources.value.filter((x) => !sameConnection(x, p)), p]
}
if (source.value) remember(source.value)
function select(p: Provider | null) {
  if (example) return
  if (p) remember(p)
  source.value = p
  emit('selected')
}
const editor = ref<'provider' | 'memory' | 'name'>(),
  label = ref(''),
  mem = ref<Memory>(),
  confirming = ref(false)
const usage = ref<MemoryUsage>('relevant')
const category = ref<MemoryCategory>('user')
const categories = { user: tr('preferences'), memory: tr('workingAgreements') }
const modes = { always: tr('always'), relevant: tr('whenRelevant'), paused: tr('paused') }
const overLimit = computed(
  () =>
    usage.value === 'always' &&
    data.value.memories.filter((m) => m.usage === 'always' && m.id !== mem.value?.id).length >= 3,
)
function editMemory(m?: Memory) {
  category.value = m?.category ?? 'user'
  usage.value = m?.usage ?? 'relevant'
  label.value = m?.body ?? ''
  mem.value = m
  editor.value = 'memory'
  confirming.value = false
}
async function updateMemory(remove = false) {
  if (remove && !confirming.value) {
    confirming.value = true
    return
  }
  const id = await change(
    remove && mem.value
      ? { kind: 'remove', entity: 'memory', id: mem.value.id }
      : {
          kind: 'memory',
          id: mem.value?.id,
          body: label.value.trim(),
          usage: usage.value,
          category: category.value,
        },
  )
  if (id !== undefined) editor.value = undefined
}
watch([label, usage, category], () => {
  confirming.value = false
})
const original = ref<Provider>(),
  type = ref<Provider['type']>('ollama'),
  base = ref(''),
  model = ref(''),
  path = ref('')
const keyInput = ref<HTMLInputElement>(),
  result = ref(''),
  models = ref<string[]>([]),
  testing = ref(false),
  fault = ref('')
const clearResults = () => {
  if (keyInput.value) keyInput.value.value = ''
  result.value = ''
  models.value = []
  fault.value = ''
  confirming.value = false
}
watch([type, base], clearResults, { flush: 'sync' })
function edit(p?: Provider) {
  original.value = p
  type.value = p?.type ?? 'ollama'
  model.value = p?.model ?? ''
  path.value = p && 'path' in p ? p.path : ''
  base.value = p?.type === 'openai' ? p.base : ''
  clearResults()
  editor.value = 'provider'
  effort.value = p && p.type !== 'ollama' ? p.effort : undefined
}
watch(model, () => {
  result.value = ''
  confirming.value = false
})
const effort = ref<Effort>()
const fields = ref<InstanceType<typeof ModelFields>>()
const visibleTools = computed(() => tools.value.filter((t) => t.supported))
watch(
  [type, base],
  () => {
    effort.value = undefined
  },
  { flush: 'sync' },
)
const cli = computed(
  () =>
    type.value === 'claude' ||
    type.value === 'codex' ||
    type.value === 'codebuddy' ||
    type.value === 'antigravity',
)
const current = computed<Provider>(() => {
  const name = model.value.trim()
  if (
    type.value === 'claude' ||
    type.value === 'codex' ||
    type.value === 'codebuddy' ||
    type.value === 'antigravity'
  )
    return { type: type.value, path: path.value, model: name || undefined, effort: effort.value }
  if (type.value === 'openai')
    return {
      type: 'openai',
      effort: effort.value,
      base: base.value.trim().replace(/\/+$/, ''),
      model: name,
    }
  return { type: 'ollama', model: name }
})
const shared = computed(() => {
  const p = original.value
  return (
    p?.type === 'openai' &&
    sources.value.some((x) => x.type === 'openai' && x.base === p.base && !matches(x, p))
  )
})
const valid = computed(() => {
  const p = current.value
  if (p.type !== 'openai') return true
  try {
    const url = new URL(p.base)
    return (
      (url.protocol === 'https:' ||
        (url.protocol === 'http:' && ['localhost', '127.0.0.1', '[::1]'].includes(url.hostname))) &&
      !url.username &&
      !url.password &&
      !url.search &&
      !url.hash
    )
  } catch {
    return false
  }
})
function levelOf(t: Tool) {
  const p = toolSource(t)
  return p.type !== 'ollama' && p.effort
    ? tr('reasoningEffort') + ' · ' + effortLabel(p.effort)
    : ''
}
function toolSource(tool: Tool): Provider {
  return sources.value.find((x) => 'path' in x && x.path === tool.path) ?? cliProvider(tool)
}
async function configure(mode: 'save' | 'probe' | 'remove') {
  if (testing.value || example) return
  const p = current.value,
    old = original.value
  if (mode === 'remove' && !confirming.value) {
    confirming.value = true
    return
  }
  testing.value = true
  fault.value = ''
  result.value = ''
  if (mode === 'probe' && 'path' in p) delete checks[p.path]
  try {
    if (mode === 'remove') {
      if (!old) return
      if (old.type === 'openai' && !shared.value) await desktop.deleteKey(old.base)
      if (matches(old, source.value)) source.value = null
      for (const w of workers.value) if (sameConnection(w.provider, old)) w.enabled = false
      sources.value = sources.value.filter((x) => !matches(x, old))
      editor.value = undefined
      return
    }
    if (!valid.value) return
    if (mode === 'probe') {
      if (!('path' in p)) models.value = []
      if (keyInput.value?.value) {
        fault.value = tr('saveTheKeyBeforeTestingTheConnection')
        return
      }
      const response = await desktop.probe(p)
      result.value = [localize(response.status), response.version].filter(Boolean).join(' · ')
      if ('path' in p) {
        showCheck(p.path, response)
        fields.value?.refresh(response)
      }
      if (!('path' in p)) {
        result.value = [
          tr('catalogChecked'),
          p.model && (response.models.includes(p.model) ? tr('listedId') : tr('unlistedId')),
        ]
          .filter(Boolean)
          .join(' · ')
      }
      if (!('path' in p) || response.models.length) {
        models.value = response.models
      }
      return
    }
    if (!('path' in p) && !p.model) return
    if (p.type === 'openai' && keyInput.value?.value) {
      await desktop.saveKey(p.base, keyInput.value.value)
      keyInput.value.value = ''
    }
    if (old) {
      if (matches(old, source.value)) source.value = p
      if (!sameConnection(p, old))
        for (const w of workers.value) if (sameConnection(w.provider, old)) w.enabled = false
      sources.value = sources.value.filter((x) => !matches(x, old))
    }
    if (source.value && sameConnection(source.value, p)) source.value = p
    remember(p)
    editor.value = undefined
  } catch (e) {
    fault.value = typeof e === 'string' ? localize(e) : tr('connectionFailedCheckYourSettings')
  } finally {
    testing.value = false
  }
}
const checks = reactive<Record<string, { busy: boolean; label: string; rows: QuotaWindow[] }>>({})
function windowLabel(minutes: number | null) {
  if (!minutes) return tr('usage')
  if (minutes % 1440 === 0) return minutes / 1440 + tr('days')
  if (minutes % 60 === 0) return minutes / 60 + tr('hours')
  return minutes + tr('min')
}
function showCheck(path: string, r: { status: string; limits?: QuotaWindow[] }) {
  const rows = r.limits ?? []
  checks[path] = {
    busy: false,
    label:
      localize(r.status) +
      (rows.length || !tools.value.some((t) => t.path === path && t.name === 'Codex CLI')
        ? ''
        : tr('usageUnavailable')),
    rows,
  }
}
async function checkQuota(t: Tool) {
  if (checks[t.path]?.busy) return
  checks[t.path] = { busy: true, label: '', rows: [] }
  const pending = checks[t.path]
  try {
    const result = await desktop.probe(toolSource(t))
    if (pending === checks[t.path]) showCheck(t.path, result)
  } catch (e) {
    if (pending !== checks[t.path]) return
    checks[t.path] = {
      busy: false,
      label: typeof e === 'string' ? localize(e) : tr('checkUnavailable'),
      rows: [],
    }
  }
}
const avatarInput = ref<HTMLInputElement>()
async function changeAvatar(event: Event) {
  const picker = event.target as HTMLInputElement
  const file = picker.files?.[0]
  if (!file) return
  picker.value = ''
  if (
    !['image/png', 'image/jpeg', 'image/webp'].includes(file.type) ||
    file.size > 5 * 1024 * 1024
  ) {
    error.value = tr('chooseAPngJpegOrWebpUnder')
    return
  }
  const url = URL.createObjectURL(file)
  try {
    const img = new Image()
    img.src = url
    await img.decode()
    const size = Math.min(img.width, img.height)
    const canvas = document.createElement('canvas')
    canvas.width = canvas.height = 160
    const ctx = canvas.getContext('2d')!
    ctx.drawImage(img, (img.width - size) / 2, (img.height - size) / 2, size, size, 0, 0, 160, 160)
    avatar.value = canvas.toDataURL('image/png')
    error.value = ''
  } catch {
    error.value = tr('couldNotReadThisImageChooseAnother')
  } finally {
    URL.revokeObjectURL(url)
  }
}
function editName() {
  label.value = profile.value === '我' ? '' : profile.value
  editor.value = 'name'
}
</script>
<template>
  <section class="page prefs">
    <template v-if="page === 'model'">
      <header class="pref-title line">
        <h2 class="grow">{{ tr('connections') }}</h2>
        <button class="primary" @click="edit()" v-if="!example">
          <Plus :size="16" />{{ tr('addService') }}
        </button>
      </header>
      <div class="pref-feature line">
        <UmiMark />
        <div class="grow">
          <b>{{
            example
              ? tr('demo')
              : disconnected
                ? providerSummary(source) + tr('unavailable')
                : source
                  ? tr('connected') + providerSummary(source)
                  : tr('notesOnly')
          }}</b>
          <small>{{
            example
              ? tr('theDemoDoesNotCallModelsOr')
              : disconnected
                ? tr('scanAgainOrChooseADifferentConnection')
                : source
                  ? tr('usedForChatAndTaskComments')
                  : tr('savedOnThisDeviceWithoutModelCalls')
          }}</small>
        </div>
        <button class="btn" v-if="source && !disconnected && !example" @click="edit(source)">
          {{ tr('modelSettings') }}
        </button>
        <button v-if="source && !example" class="ghost" @click="select(null)">
          {{ tr('switchToNotesOnly') }}
        </button>
      </div>
      <template v-if="!example">
        <template v-if="sources.some((p) => !('path' in p))"
          ><h3 class="pref-section">{{ tr('modelServices') }}</h3>
          <div class="pref-group">
            <div
              v-for="(p, i) in sources.filter((p) => !('path' in p))"
              :key="i"
              class="line setting"
            >
              <span class="pref-icon"><Server :size="18" /></span>
              <div class="grow">
                <b>{{ p.model }}</b><small>{{
                  p.type === 'openai'
                    ? tr('openaiCompatible') + p.base
                    : 'Ollama · http://127.0.0.1:11434'
                }}</small>
              </div>
              <span class="using" v-if="matches(p, source)"
                ><Check :size="15" />{{ tr('inUse') }}</span
              >
              <button v-else class="btn" @click="select(p)">{{ tr('useForUmi') }}</button>
              <button class="icon" :aria-label="tr('editService')" @click="edit(p)">
                <Pencil :size="15" />
              </button>
            </div></div
        ></template>
        <div class="pref-section line">
          <h3 class="grow">{{ tr('localTools') }}</h3>
          <button class="ghost" :disabled="scanning" @click="scan">
            <RefreshCw :size="14" />{{ scanning ? tr('scanning') : tr('scanAgain') }}
          </button>
        </div>
        <div class="pref-group">
          <div class="line setting" v-for="t in visibleTools" :key="t.name + t.path">
            <span class="pref-icon"><Terminal :size="18" /></span>
            <div class="grow">
              <b>{{ t.name }}</b>
              <small v-if="levelOf(t)">{{ levelOf(t) }}</small>
              <div
                v-if="t.supported && (t.name === 'Claude Code' || t.name === 'Codex CLI')"
                class="quota"
              >
                <button
                  type="button"
                  class="quota-link"
                  :disabled="checks[t.path]?.busy"
                  @click="checkQuota(t)"
                >
                  {{
                    checks[t.path]?.busy
                      ? tr('checking')
                      : t.name === 'Codex CLI'
                        ? checks[t.path]
                          ? tr('refreshUsage')
                          : tr('viewUsage')
                        : tr('checkSignIn')
                  }}
                </button>
                <span v-if="checks[t.path]" role="status">{{ checks[t.path]?.label }}</span>

                <div v-for="(q, i) in checks[t.path]?.rows" :key="i" class="quota-window">
                  <span>{{ windowLabel(q.minutes) }} {{ tr('remaining') }} {{ q.remaining }}%</span>
                  <span v-if="q.reset"
                    >{{
                      new Date(q.reset * 1000).toLocaleString(locale, {
                        month: 'numeric',
                        day: 'numeric',
                        hour: '2-digit',
                        minute: '2-digit',
                        hour12: false,
                      })
                    }}
                    {{ tr('reset') }}</span
                  >
                </div>
              </div>
            </div>
            <template v-if="t.supported">
              <span class="using" v-if="matches(toolSource(t), source)"
                ><Check :size="15" />{{ tr('inUse') }}</span
              >
              <button class="btn" v-else @click="select(toolSource(t))">
                {{ tr('useForUmi') }}
              </button>
              <button
                class="btn cli-picker"
                :aria-label="tr('chooseModelAlt') + t.name"
                :title="toolSource(t).model || tr('chooseModel')"
                @click="edit(toolSource(t))"
              >
                <span class="ell">{{
                  toolSource(t).model || tr('defaultModel')
                }}</span><ChevronRight :size="14" />
              </button>
            </template>
          </div>
          <div class="setting line" v-if="!visibleTools.length">
            <Terminal :size="17" />{{ scanning ? tr('detecting') : tr('noCompatibleToolsFound') }}
          </div>
        </div>
        <p class="pref-note">{{ tr('clisUseYourLocalSignInAnd') }}</p>
        <button class="pref-route" @click="emit('navigate', 'auth')">
          <ShieldCheck :size="15" />{{ tr('whatTheModelCanAccess') }}<ChevronRight :size="14" />
        </button>
        <ModelHistory :tools />
      </template>
    </template>
    <MemorySettings
      v-else-if="page === 'memory'"
      @edit="editMemory"
      @origin="emit('origin', $event)"
    />
    <template v-else-if="page === 'auth'">
      <header class="pref-title line">
        <h2>{{ tr('profileAccess') }}</h2>
      </header>
      <div class="pref-feature line">
        <button
          class="avatar-picker"
          :aria-label="tr('changePhoto')"
          :title="tr('changePhoto')"
          @click="avatarInput?.click()"
        >
          <UserAvatar />
        </button>
        <input
          ref="avatarInput"
          type="file"
          accept="image/png,image/jpeg,image/webp"
          hidden
          @change="changeAvatar"
        />
        <div class="grow">
          <b>{{ profile === '我' ? tr('profile') : profile }}</b><small
            >{{ profile === '我' ? tr('setANicknameForUmiToUse') : tr('umiWillUseThisName')
            }}{{ tr('yourPhotoStaysOnThisDevice') }}</small
          >
        </div>
        <button class="ghost" @click="avatarInput?.click()">{{ tr('changePhoto') }}</button>
        <button v-if="avatar" class="ghost" @click="avatar = ''">{{ tr('removePhoto') }}</button>
        <button class="btn" @click="editName">{{ tr('editNickname') }}</button>
      </div>
      <label class="language-row">
        <span>{{ tr('languageRegion') }}</span>
        <select aria-label="Language / 语言" v-model="language">
          <option value="system">{{ tr('systemDefault') }}</option>
          <option lang="zh-CN" value="zh-CN">简体中文</option>
          <option lang="en" value="en">English</option>
        </select>
      </label>
      <h3 class="pref-section">{{ tr('dataAccess') }}</h3>
      <div class="pref-group">
        <div class="setting line">
          <span class="pref-icon"><Server :size="18" /></span>
          <div class="grow">
            <b>{{ tr('mainModel') }} {{ providerSummary(source) }}</b
            ><small>{{ tr('maySeeRecentChatCalendarEventsMemories') }}</small>
          </div>
          <button class="btn" @click="emit('navigate', 'model')">
            {{ tr('manageConnections') }}
          </button>
        </div>
        <div class="setting line">
          <span class="pref-icon"><ShieldCheck :size="18" /></span>
          <div class="grow">
            <b>{{ tr('chatFiles') }}</b><small>{{ tr('chatFilesHelp') }}</small>
          </div>
          <button
            type="button"
            class="btn"
            role="switch"
            :aria-label="tr('chatFiles')"
            :aria-checked="localFiles"
            :disabled="example"
            @click="localFiles = !localFiles"
          >
            {{ localFiles ? tr('chatFilesOn') : tr('chatFilesOff') }}
          </button>
        </div>
        <div class="setting line">
          <span class="pref-icon"><Boxes :size="18" /></span>
          <div class="grow">
            <b>{{ tr('taskCommentsAndDelegation') }}</b><small>{{
              tr('theMainModelMayReadTheTask')
            }}</small>
          </div>
          <button class="btn" @click="emit('navigate', 'agent')">{{ tr('manageAgents') }}</button>
        </div>
        <div class="setting line">
          <span class="pref-icon"><Fingerprint :size="18" /></span>
          <div class="grow">
            <b>{{ tr('learning') }} {{ data.learning ? tr('on') : tr('off') }}</b
            ><small>{{ tr('learnsFromTheMainChatOnly') }}</small>
          </div>
          <button class="btn" @click="emit('navigate', 'memory')">{{ tr('manageMemory') }}</button>
        </div>
      </div>
      <h3 class="pref-section">{{ tr('localStorage') }}</h3>
      <p class="pref-note">{{ tr('theLocalDatabaseHasNoExtraEncryption') }}</p>
      <DataSettings v-if="!example" />
    </template>
    <Agents v-else @connect="emit('navigate', 'model')" />
  </section>
  <Dialog
    v-if="editor === 'provider'"
    :title="
      type === 'openai' || type === 'ollama'
        ? original
          ? tr('editService')
          : tr('addService')
        : toolNames[type]
    "
    :error="fault"
    @close="
      () => {
        if (!testing) editor = undefined
      }
    "
  >
    <form @submit.prevent="configure('save')">
      <div class="dbody">
        <template v-if="!cli">
          <label
            >{{ tr('serviceType')
            }}<select v-model="type" :disabled="!!original || testing">
              <option value="ollama">Ollama</option>
              <option value="openai">{{ tr('openaiCompatibleAlt') }}</option>
            </select></label
          >
          <template v-if="type === 'openai'">
            <label
              >{{ tr('serviceUrl')
              }}<input
                type="url"
                :aria-invalid="!!base && !valid"
                :aria-describedby="base && !valid ? 'address-error' : undefined"
                v-model="base"
                required
                placeholder="https://api.openai.com/v1"
                :disabled="!!original || testing"
            /></label>
            <small class="danger" id="address-error" v-if="base && !valid">{{
              tr('useAnHttpsUrlWithoutCredentialsOr')
            }}</small>
            <label
              >API Key<input
                ref="keyInput"
                @input="result = ''"
                type="password"
                autocomplete="new-password"
                :disabled="testing || !valid"
                :placeholder="tr('leaveBlankToKeepTheSavedKey')"
            /></label>
            <small>{{ tr('servicesAtThisAddressShareTheKey') }}</small>
          </template>
          <p v-else>{{ tr('localOllama12700111434') }}</p>
        </template>
        <label v-if="!cli"
          >{{ tr('modelName')
          }}<input
            v-model="model"
            @input="effort = undefined"
            maxlength="128"
            data-suggestions="models"
            autocomplete="off"
            :disabled="testing"
            required
            :placeholder="tr('enterANameOrTestTheConnection')"
        /></label>
        <ModelFields
          ref="fields"
          :provider="current"
          v-model:model="model"
          v-model:effort="effort"
          :disabled="testing"
        />
        <small
          v-if="
            original &&
            !sameConnection(current, original) &&
            workers.some((w) => w.enabled && sameConnection(w.provider, original!))
          "
          >{{ tr('savingPausesAgentsThatUseTheOld') }}</small
        >
        <datalist id="models"><option v-for="m in models" :key="m" :value="m" /></datalist>
        <small>{{ cli ? tr('cliCheckScope') : tr('catalogScope') }}</small>
        <div class="line">
          <button
            type="button"
            class="btn"
            :disabled="!valid || testing"
            @click="configure('probe')"
          >
            {{ testing ? tr('connecting') : tr('testConnection') }}</button><small role="status">{{
            result
          }}</small>
        </div>
        <small class="danger" v-if="confirming"
          >{{ tr('removeThisConfiguration')
          }}{{ type === 'openai' && !shared ? tr('andItsSavedKey') : '' }}？</small
        >
      </div>
      <footer class="dfoot">
        <button
          v-if="original && !cli"
          type="button"
          class="ghost danger"
          :disabled="testing"
          @click="configure('remove')"
        >
          <Trash2 :size="15" />{{ confirming ? tr('confirmRemoval') : tr('removeService') }}
        </button>
        <span class="grow" /><button
          type="button"
          class="btn"
          :disabled="testing"
          @click="editor = undefined"
        >
          {{ tr('cancel') }}</button
        ><button
          type="submit"
          class="primary"
          :disabled="!valid || testing || (!model.trim() && !cli)"
        >
          {{ tr('save') }}
        </button>
      </footer>
    </form>
  </Dialog>
  <Dialog
    v-else-if="editor"
    :title="editor === 'name' ? tr('editNickname') : mem ? tr('editMemory') : tr('addMemory')"
    :error="error"
    @close="editor = undefined"
  >
    <form
      @submit.prevent="
        editor === 'name' ? ((profile = label.trim()), (editor = undefined)) : updateMemory()
      "
    >
      <div class="dbody">
        <label v-if="editor === 'name'"
          >{{ tr('nickname') }}<input autofocus v-model="label" maxlength="32" /></label
        ><template v-else
          ><label
            >{{ tr('content')
            }}<textarea
              autofocus
              v-model="label"
              maxlength="1000"
              rows="4"
              :placeholder="
                category === 'user'
                  ? tr('forExampleKeepWednesdayEveningsFree')
                  : tr('forExampleStartDesignReviewsByComparing')
              "
            />
          </label>
          <div class="line">
            <label class="grow"
              >{{ tr('category')
              }}<select v-model="category">
                <option v-for="(name, key) in categories" :key="key" :value="key">
                  {{ name }}
                </option>
              </select></label
            >
            <label class="grow"
              >{{ tr('usageAlt')
              }}<select v-model="usage" :aria-invalid="overLimit">
                <option v-for="(label, key) in modes" :key="key" :value="key">{{ label }}</option>
              </select></label
            >
          </div>
          <small v-if="overLimit" class="danger">{{
            tr('threeMemoriesAreAlreadyPinnedChangeOne')
          }}</small>
          <small v-else>{{
            usage === 'always'
              ? tr('sharedWithTheMainModelInEvery')
              : usage === 'paused'
                ? tr('hiddenFromTheMainModelOriginalMessages')
                : tr('sharedWithTheMainModelWhenRelevant')
          }}</small>
        </template>
      </div>
      <footer class="dfoot">
        <button
          v-if="mem && editor === 'memory'"
          type="button"
          class="danger ghost"
          :disabled="writing"
          @click="updateMemory(true)"
        >
          {{ confirming ? tr('confirmRemoval') : tr('removeMemory') }}</button><span
          class="grow"
        /><button type="button" class="btn" :disabled="writing" @click="editor = undefined">
          {{ tr('cancel') }}</button
        ><button
          type="submit"
          class="primary"
          :disabled="writing || !label.trim() || (editor === 'memory' && overLimit)"
        >
          {{ tr('save') }}
        </button>
      </footer>
    </form></Dialog
  >
</template>

<style scoped>
.language-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  margin: 16px 0 0;
  padding: 0 4px;
}
.language-row select {
  width: auto;
  min-width: 150px;
}
.avatar-picker {
  padding: 0;
  border-radius: 50%;
  flex: none;
}
.avatar-picker .avatar {
  width: 54px;
  height: 54px;
  font-size: 19px;
}
.prefs .cli-picker {
  max-width: min(200px, 25vw);
  flex-shrink: 0;
  gap: 4px;
}
.cli-picker svg {
  flex: none;
}
.pref-feature input[hidden] {
  display: none;
}
</style>
