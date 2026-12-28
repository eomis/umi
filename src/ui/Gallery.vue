<script setup lang="ts">
import DateField from './DateField.vue'
import { dayKey } from '../domain'
import { tr } from '../i18n'
import { reactive, ref } from 'vue'
import ReviewCheck from './ReviewCheck.vue'
import CalendarPreview from './CalendarPreview.vue'
import ToolOutput from './ToolOutput.vue'
import DesktopSettings from '../DesktopSettings.vue'
import RestorePreview from '../RestorePreview.vue'
import type { DesktopControls } from '../useDesktop'
import UmiMark from './UmiMark.vue'
import Button from './Button.vue'
import Input from './Input.vue'
import AgentStatus from './AgentStatus.vue'
import Dialog from './Dialog.vue'
import StatusMark from './StatusMark.vue'
import { states } from '../domain'
const controls = reactive<DesktopControls>({
  available: true,
  busy: false,
  enabled: { shortcut: true, tray: false, notifications: false },
  failed: { notifications: true },
  toggle(id) {
    controls.enabled[id] = !controls.enabled[id]
    controls.failed[id] = false
  },
})
const previewBackup = ref(false)
const restoreError = ref(false)
const permitted = ref(false)
const trusted = ref(false)
const restored = ref(false)
const imported = ref(false)
const timedOut = ref(true)
const event = {
  day: '2030-06-02',
  time: '09:00',
  title: 'QuarterlyPlanningAndAccessibilityReviewWithInternationalPartners'.repeat(3),
}
const open = ref(false),
  title = ref('')
const previewDate = ref(dayKey(new Date()))
</script>
<template>
  <main class="gallery">
    <div class="line">
      <UmiMark wordmark :size="32" />
      <h1>{{ tr('desktopComponents') }}</h1>
    </div>
    <h2>{{ tr('typographyAndColors') }}</h2>
    <p>
      {{ tr('developerToolNavigation') }}&emsp;<small>{{ tr('today1127') }}</small>
    </p>
    <div class="row">
      <span
        v-for="c in ['ink', 'muted', 'line', 'canvas', 'bubble', 'fill', 'signal', 'danger']"
        :key="c"
        ><i :style="{ background: 'var(--' + c + ')' }"></i>{{ c }}</span
      >
    </div>
    <h2>{{ tr('assistantStatus') }}</h2>
    <div class="row">
      <UmiMark :size="34" motion="idle" :alt="tr('idle')" /><UmiMark
        :size="34"
        motion="thinking"
        :alt="tr('think')"
      /><UmiMark :size="34" motion="working" :alt="tr('run')" /><UmiMark
        :size="34"
        motion="done"
        :alt="tr('done')"
      />
    </div>
    <div class="tw:flex tw:flex-wrap tw:gap-4" role="group" :aria-label="tr('assistantStatus')">
      <AgentStatus state="running" :label="tr('thinking')" />
      <AgentStatus state="waiting" :label="tr('needsReview')" />
      <AgentStatus state="done" :label="tr('completed')" />
      <AgentStatus state="failed" :label="tr('failed')" />
    </div>
    <h2>{{ tr('status') }}</h2>
    <div class="row"><StatusMark v-for="(_, k) in states" :key="k" :status="k" /></div>
    <h2>{{ tr('action') }}</h2>
    <div class="row">
      <Button variant="primary" @click="open = true">{{ tr('openDialog') }}</Button><Button>{{
        tr('cancel')
      }}</Button
      ><Button variant="ghost">{{ tr('viewSource') }}</Button
      ><Button disabled>{{ tr('saving') }}</Button>
    </div>
    <h2>{{ tr('form') }}</h2>
    <label>{{ tr('title') }}<Input :placeholder="tr('whatNeedsFollowingUp')" /></label
    ><label
      >{{ tr('comments')
      }}<textarea rows="3" :placeholder="tr('addAConclusionOrContext')"></textarea>
    </label>
    <DesktopSettings :controls="controls" />
    <DesktopSettings :controls="{ ...controls, available: false, failed: {} }" />
    <h2>{{ tr('backupTitle') }}</h2>
    <Button @click="previewBackup = true">{{ tr('backupPreview') }}</Button>
    <RestorePreview
      v-if="previewBackup"
      :preview="{
        created: 1700000000,
        schema: 9,
        messages: 12432,
        tasks: 103,
        docs: 27,
        dates: 19,
        drafts: 0,
      }"
      :filename="'umi-backup-' + 'example-'.repeat(10) + '2026.umi'"
      :error="restoreError ? tr('backupChanged') : ''"
      :blocked="restoreError"
      @confirm="restoreError = true"
      @close="previewBackup = restoreError = false"
    />
    <section class="reviews">
      <small>{{ tr('theDemoDoesNotCallModelsOr') }}</small>
      <h2>{{ tr('toolPermissions') }}</h2>
      <ReviewCheck v-model="permitted">{{ tr('toolCount') }}</ReviewCheck>
      <ReviewCheck disabled>{{ tr('toolCreate') }}</ReviewCheck>
      <Button :disabled="!permitted" @click="timedOut = false">{{ tr('toolApprove') }}</Button>
      <h2>{{ tr('toolCount') }}</h2>
      <p v-if="timedOut" role="alert">{{ tr('toolTimeout') }}</p>
      <template v-else
        ><b role="status">{{ tr('toolSucceeded') }}</b
        ><ToolOutput count result="2 6 38"
      /></template>
      <h2>{{ tr('backupImport') }}</h2>
      <small>{{ tr('backupOverwrite') }}</small>
      <ReviewCheck v-model="trusted" :disabled="restored">{{ tr('backupTrust') }}</ReviewCheck>
      <Button :disabled="!trusted || restored" @click="restored = true">{{
        tr('backupReplace')
      }}</Button>
      <p role="status" v-if="restored">{{ tr('backupDone') }}</p>
      <h2>{{ tr('calendarFiles') }}</h2>
      <p>{{ tr('validEvents') }} 1 · {{ tr('existingCount') }} 0 · {{ tr('skippedEvents') }} 2</p>
      <CalendarPreview :events="[event]" />
      <Button :disabled="imported" @click="imported = true">{{ tr('importDates') }}</Button>
      <p role="status" v-if="imported">{{ tr('addedCount') }} 1</p>
    </section>
    <Dialog v-if="open" :title="tr('newTask')" @close="open = false"
      ><form @submit.prevent="open = false">
        <div class="dbody">
          <label
            >{{ tr('taskTitle')
            }}<Input
              v-model="title"
              required
              maxlength="120"
              :placeholder="tr('whatNeedsFollowingUp')"
              autofocus
          /></label>
          <label
            >{{ tr('description')
            }}<textarea rows="3" :placeholder="tr('addContextOrAnExpectedOutcome')"></textarea>
          </label>
          <label
            >{{ tr('space')
            }}<select>
              <option>{{ tr('noSpace') }}</option>
              <option>{{ tr('work') }}</option>
            </select></label
          >
          <label>{{ tr('date') }}<DateField type="date" v-model="previewDate" required /></label>
        </div>
        <footer class="dfoot">
          <Button @click="open = false">{{ tr('cancel') }}</Button><Button
            type="submit"
            variant="primary"
            :disabled="!title.trim()"
            >{{ tr('createTask') }}</Button
          >
        </footer>
      </form></Dialog
    >
  </main>
</template>
<style scoped>
.gallery {
  max-width: 830px;
  margin: auto;
  height: 100vh;
  overflow: auto;
  padding: 36px;
  width: 100%;
}
section {
  overflow-wrap: anywhere;
}
[role='alert'] {
  color: var(--danger);
}
.row {
  flex-wrap: wrap;
  display: flex;
  gap: 24px;
  align-items: center;
}
i {
  display: block;
  border-radius: 6px;
  height: 40px;
  width: 80px;
  border: 1px solid var(--line);
}
h2 {
  margin: 24px 0 10px;
  font-size: 17px;
}
h1 {
  font-size: 23px;
}
.gallery .row:hover {
  background: none;
}
label {
  font-size: 13px;
  display: block;
  margin: 10px 0 0;
}
</style>
