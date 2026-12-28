<script setup lang="ts">
import { ref } from 'vue'
import { tr } from './i18n'
import { desktop } from './native'
import { grantsForSave, noGrants, toolError, type Policy } from './tools'
import Dialog from './ui/Dialog.vue'

const emit = defineEmits<{ saved: [policy: Policy] }>()
const showing = ref(false),
  busy = ref(false),
  error = ref(''),
  names = ref('')
const draft = ref(noGrants())
const revision = ref(-1)
async function open() {
  error.value = ''
  busy.value = true
  showing.value = true
  revision.value = -1
  try {
    const policy = await desktop.tool({ kind: 'policy' })
    draft.value = policy.grants
    revision.value = policy.revision
    names.value = policy.grants.allow.join(', ')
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
    const policy = await desktop.tool({
      kind: 'configure',
      revision: revision.value,
      grants: revoke ? noGrants() : grantsForSave(draft.value, names.value),
    })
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
  <button class="btn" type="button" :disabled="busy" @click="open">
    {{ tr('toolPermissions') }}
  </button>
  <Teleport to="#app"
    ><Dialog v-if="showing" :title="tr('toolPermissions')" :error="error" @close="showing = false">
      <form @submit.stop.prevent="save()">
        <div class="dbody" v-if="revision >= 0">
          <small>{{ tr('toolScope') }}</small>
          <label
            >{{ tr('toolRoot')
            }}<input
              autofocus
              v-model="draft.root"
              maxlength="1024"
              :required="draft.read || draft.create || draft.count || draft.skill"
              :placeholder="tr('toolRootHint')"
          /></label>
          <div class="checks">
            <label class="check"
              ><input type="checkbox" v-model="draft.read" />{{ tr('toolRead') }}</label
            >
            <label class="check"
              ><input type="checkbox" v-model="draft.create" />{{ tr('toolCreate') }}</label
            >
            <label class="check"
              ><input type="checkbox" v-model="draft.count" />{{ tr('toolCount') }}</label
            >
            <label class="check"
              ><input type="checkbox" v-model="draft.skill" />{{ tr('toolSkill') }}</label
            >
          </div>
          <small>{{ tr('toolLimits') }}</small>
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
        </div>
        <footer class="dfoot">
          <button
            type="button"
            class="ghost danger"
            :disabled="busy || revision < 0"
            @click="save(true)"
          >
            {{ tr('toolRevoke') }}
          </button>
          <span class="grow" />
          <button type="button" class="btn" @click="showing = false">{{ tr('cancel') }}</button>
          <button type="submit" class="primary" :disabled="busy || revision < 0">
            {{ tr('save') }}
          </button>
        </footer>
      </form>
    </Dialog></Teleport
  >
</template>
<style scoped>
.checks {
  display: grid;
  gap: 9px;
}
</style>
