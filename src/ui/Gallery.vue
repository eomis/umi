<script setup lang="ts">
import { tr } from '../i18n'
import { reactive, ref } from 'vue'
import DesktopSettings from '../DesktopSettings.vue'
import type { DesktopControls } from '../useDesktop'
import UmiMark from './UmiMark.vue'
import Button from './Button.vue'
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
const open = ref(false),
  title = ref('')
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
    <label>{{ tr('title') }}<input :placeholder="tr('whatNeedsFollowingUp')" /></label
    ><label
      >{{ tr('comments')
      }}<textarea rows="3" :placeholder="tr('addAConclusionOrContext')"></textarea>
    </label>
    <DesktopSettings :controls="controls" />
    <DesktopSettings :controls="{ ...controls, available: false, failed: {} }" />
    <Dialog v-if="open" :title="tr('newTask')" @close="open = false"
      ><form @submit.prevent="open = false">
        <div class="dbody">
          <label
            >{{ tr('taskTitle')
            }}<input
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
.row {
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
