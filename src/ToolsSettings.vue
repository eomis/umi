<script setup lang="ts">
import { computed, ref } from 'vue'
import { tr } from './i18n'
import { desktop } from './native'
import {
  grantCreate,
  grantsForSave,
  noGrants,
  permitted,
  toolError,
  type FileProposal,
  type Policy,
} from './tools'
import ReviewCheck from './ui/ReviewCheck.vue'
import Dialog from './ui/Dialog.vue'

async function chooseFolder() {
  busy.value = true
  error.value = ''
  try {
    const path = await desktop.chooseToolFolder()
    if (path) draft.value.root = path
  } catch {
    error.value = tr('toolFolderError')
  } finally {
    busy.value = false
  }
}
const props = defineProps<{ initial?: Policy; proposal?: FileProposal }>()
const emit = defineEmits<{ saved: [policy: Policy]; close: [] }>()
const showing = ref(!!props.initial),
  busy = ref(false),
  error = ref(''),
  names = ref('')
const draft = ref(noGrants())
const revision = ref(-1)
const hasAccess = ref(false)
const needsRoot = computed(
  () =>
    !!props.proposal ||
    draft.value.read ||
    draft.value.create ||
    draft.value.count ||
    draft.value.skill,
)
function adopt(policy: Policy) {
  draft.value = { ...policy.grants }
  revision.value = policy.revision
  names.value = policy.grants.allow.join(', ')
  hasAccess.value = permitted(policy.grants).length > 0
}
if (props.initial) adopt(props.initial)
function close() {
  if (busy.value) return
  showing.value = false
  emit('close')
}
async function open() {
  error.value = ''
  busy.value = true
  showing.value = true
  revision.value = -1
  try {
    adopt(await desktop.tool({ kind: 'policy' }))
  } catch (e) {
    error.value = toolError(e)
  } finally {
    busy.value = false
  }
}
async function save(revoke = false) {
  if (busy.value || revision.value < 0) return
  busy.value = true
  error.value = ''
  try {
    const grants = revoke
      ? noGrants()
      : props.proposal && props.initial
        ? grantCreate(props.initial.grants, draft.value.root)
        : grantsForSave(draft.value, names.value)
    const policy = await desktop.tool({ kind: 'configure', revision: revision.value, grants })
    emit('saved', policy)
    showing.value = false
  } catch (e) {
    error.value = toolError(e)
  } finally {
    busy.value = false
  }
}
</script>
<template>
  <button v-if="!initial" class="btn" type="button" :disabled="busy" @click="open">
    {{ tr('toolPermissions') }}
  </button>
  <Dialog
    v-if="showing"
    :title="proposal ? tr('toolCreate') : tr('toolPermissions')"
    :error="error"
    @close="close"
  >
    <form @submit.prevent="save()">
      <div class="dbody" v-if="revision >= 0">
        <template v-if="proposal">
          <div>
            <small>{{ tr('sourceComment') }} #{{ proposal.source }}</small>
            <p class="filename">{{ proposal.path }}</p>
          </div>
          <small>{{ tr('toolGrantPurpose') }}</small>
        </template>
        <div class="scope">
          <small>{{ tr('toolScope') }}</small>
          <small v-if="hasAccess">{{ tr('toolRevokeScope') }}</small>
        </div>
        <div class="folder-choice">
          <label for="tool-folder">{{ tr('toolRoot') }}</label>
          <button
            v-if="!proposal || !initial?.grants.root"
            type="button"
            class="btn"
            :disabled="busy"
            @click="chooseFolder"
          >
            {{ tr('chooseFolder') }}
          </button>
        </div>
        <input
          id="tool-folder"
          v-model="draft.root"
          autofocus
          maxlength="1024"
          :required="needsRoot"
          :readonly="!!(proposal && initial?.grants.root)"
          :placeholder="tr('toolRootHint')"
        />
        <template v-if="!proposal">
          <div class="checks">
            <ReviewCheck v-model="draft.read">{{ tr('toolRead') }}</ReviewCheck>
            <ReviewCheck v-model="draft.create">{{ tr('toolCreate') }}</ReviewCheck>
            <ReviewCheck v-model="draft.count">{{ tr('toolCount') }}</ReviewCheck>
            <ReviewCheck v-model="draft.skill">{{ tr('toolSkill') }}</ReviewCheck>
          </div>
          <small>{{ tr('toolLimits') }}</small>
          <small v-if="initial">{{ tr('toolAdvancedSettings') }}</small>
          <template v-else>
            <label
              >{{ tr('toolEndpoint')
              }}<input
                v-model="draft.endpoint"
                type="url"
                maxlength="64"
                placeholder="http://127.0.0.1:8080/mcp"
            /></label>
            <label v-if="draft.endpoint.trim()"
              >{{ tr('toolAllow')
              }}<input v-model="names" maxlength="2600" placeholder="lookup, summarize"
            /></label>
            <small>{{ tr('toolTrust') }}</small>
          </template>
        </template>
      </div>
      <footer class="dfoot">
        <button
          v-if="hasAccess && !proposal"
          type="button"
          class="ghost danger"
          :disabled="busy"
          @click="save(true)"
        >
          {{ tr('toolRevoke') }}
        </button>
        <span class="grow" />
        <button type="button" class="btn" :disabled="busy" @click="close">
          {{ tr('cancel') }}
        </button>
        <button
          type="submit"
          class="primary"
          :disabled="busy || revision < 0 || (needsRoot && !draft.root.trim())"
        >
          {{ proposal ? tr('toolGrantReview') : tr('save') }}
        </button>
      </footer>
    </form>
  </Dialog>
</template>
<style scoped>
.folder-choice {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}
.checks,
.scope {
  display: grid;
  gap: 9px;
}
.scope small {
  line-height: 1.55;
  color: var(--muted);
}
.filename {
  margin: 3px 0 0;
  font-weight: 600;
  overflow-wrap: anywhere;
}
</style>
