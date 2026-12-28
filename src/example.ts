import { tr } from './i18n'
import { planImport } from './calendar'
import { dayKey, empty, type Action, type Workspace, type Status } from './domain'
// Isolated walkthrough. No credentials, provider calls, or writes to the desktop store.
function date(delta: number) {
  const d = new Date()
  d.setDate(d.getDate() + delta)
  return d
}
const timestamp = (time: string, delta = 0) =>
  new Date(dayKey(date(delta)) + 'T' + time).getTime() / 1000
export function story(): Workspace {
  const data = empty()
  data.spaces = ['Studio', tr('sideProject'), tr('personalAlt')].map((name, i) => ({
    id: i + 1,
    name,
  }))
  const tasks: [string, number, Status, string, boolean?, number?][] = [
    [tr('developerToolNavigation'), 1, 'mine', tr('theNarrowLayoutIsReadyTheBeta'), true],
    [tr('chooseATrailForSaturday'), 3, 'mine', tr('tryTheLakesideRouteOnSaturdayMorning')],
    [tr('windowsInstallation'), 1, 'active', tr('macosAndLinuxPassedRetryingTheWindows'), false, 7],
    [
      tr('summarizeTheFirstInterviews'),
      2,
      'active',
      tr('separateQuotesAndConclusionsAcrossThreeInterviews'),
    ],
    [
      tr('writeReleaseNotes'),
      1,
      'waiting',
      tr('waitForANavigationDecisionBeforeDrafting'),
      false,
      7,
    ],
    [
      tr('compareOpenSourceAssistants'),
      2,
      'done',
      tr('comparedLocalExecutionStorageAndTaskTracking'),
    ],
    [tr('studioBeta'), 1, 'waiting', tr('prepareABetaChecklistAfterInstallationChecks'), true],
    [tr('collectFeedback'), 2, 'waiting', tr('waitingForTwoTestersToRespondOn')],
    [tr('nextWeekSWorkouts'), 3, 'done', tr('strengthTrainingOnMondayAndThursdayKeep')],
  ]
  data.tasks = tasks.map(([title, space, status, description, pinned, parent], n) => ({
    id: n + 1,
    title,
    space,
    status,
    description,
    archived: false,
    pinned: !!pinned,
    parent: parent ?? null,
    source: null,
    updated: timestamp('11:27'),
    revision: 1,
  }))
  data.tasks[0]!.checklist = [
    { text: tr('decideWhereNavigationGoes'), done: true },
    { text: tr('testThe1024PxLayout'), done: true },
    { text: tr('chooseTheBetaVersion'), done: false },
  ]
  data.tasks[0]!.properties = {
    下一步: tr('decideWhetherToUseV3InThe'),
    完成条件: tr('needsMyApproval'),
    内测批次: tr('round2'),
  }
  data.tasks[1]!.properties = {
    下一步: tr('decideWhetherToTakeTheLakesideTrail'),
    集合点: tr('northGate'),
    最晚返回: '11:00',
  }
  data.tasks[2]!.properties = { 失败环节: tr('downloadDependencies') }
  const lines: [string, string, 'user' | 'assistant', number?][] = [
    ['10:17', tr('onlyRetryTheFailingWindowsSetupKeep'), 'user'],
    ['10:18', tr('updatedWindowsInstallationILlRetryOnly'), 'assistant', 3],
    ['11:29', tr('whatNeedsMyAttention'), 'user'],
    ['11:29', tr('twoTasksNeedYourInputTwoMore'), 'assistant'],
  ]
  data.messages = lines.map(([time, body, role, task], n) => ({
    id: n + 1,
    body,
    role,
    created: timestamp(time),
    receipt: null,
    task: task ?? null,
    undone: false,
  }))
  const posts: [number, string, string, 'user' | 'assistant', number][] = [
    [1, '16:12', tr('weSwitchToolsOftenCompareTopAnd'), 'user', -2],
    [1, '17:40', tr('theFirstSketchPlacesPreviewAndDebug'), 'assistant', -2],
    [1, '13:32', tr('bothDesignsSwitchInOneClickThe'), 'assistant', -1],
    [1, '18:24', tr('useTheSidebarCollapseTheFileTree'), 'user', -1],
    [1, '11:27', tr('updatedTheLayoutAt1024PxThe'), 'assistant', 0],
    [2, '20:10', tr('letSHikeSaturdayMorningAndBe'), 'user', -1],
    [2, '20:45', tr('tryTheLakesideTrailFromTheNorth'), 'assistant', -1],
    [3, '09:35', tr('onlyRetryFailuresAndKeepPassingResults'), 'user', 0],
    [4, '15:00', tr('separateQuotesFromAssumptionsAndIncludeThe'), 'user', -1],
  ]
  data.comments = posts.map(([task, time, body, role, offset], n) => ({
    id: n + 1,
    task,
    role,
    body,
    created: timestamp(time, offset),
  }))
  const docs: [number, string, string, string][] = [
    [1, '网页', tr('navigationNarrowScreens'), tr('v3At1024PxTheTreeStarts')],
    [1, '网页', tr('compareNavigationLayouts'), tr('v2BothLayoutsSwitchInOneClick')],
    [3, '表格', tr('installationChecklist'), tr('macosPassedNlinuxPassedNwindowsDownloadTimed')],
    [2, '文档', tr('halfDayHike'), tr('lakesideTrail6KmNleaveTheNorth')],
    [6, '文档', tr('personalAssistantResearch'), tr('trialNotesNlocalClisCanReuseA')],
    [9, '表格', tr('trainingCalendar'), tr('mon1830StrengthTraining45Min')],
    [1, '网页', tr('navigationSketch'), tr('topBarV1NleaveMoreWidthFor')],
  ]
  data.docs = docs.map(([task, kind, title, body], n) => ({
    id: n + 1,
    task,
    kind,
    title,
    body,
    created: timestamp('10:06', -n),
  }))
  const dates: [string, string, number, number | null][] = [
    ['14:30', tr('reviewNavigation'), 0, 1],
    ['17:00', tr('summarizeProgress'), 0, null],
    ['10:00', tr('betaChecks'), 1, 7],
    ['18:30', tr('strengthTraining'), 1, 9],
    ['15:00', tr('followUpWithTesters'), 3, 8],
    ['08:30', tr('weekendHike'), 6, 2],
  ]
  data.dates = dates.map(([time, title, offset, task], i) => ({
    id: i + 1,
    time,
    title,
    day: dayKey(date(offset)),
    task,
    kind: i === 0 ? '截止' : '日程',
  }))
  // Match the shape of a saved desktop reply. The walkthrough has two
  // predefined decisions in this order and never runs a ranking algorithm.
  const overview = {
    pending: 2,
    active: 2,
    overdue: 0,
    items: [0, 5].map((dateIndex, index) => {
      const task = data.tasks[index]!
      const { id, kind, day, time } = data.dates[dateIndex]!
      return {
        id: task.id,
        revision: task.revision,
        title: task.title,
        next: task.properties!.下一步!,
        reason: 'date' as const,
        date: { id, kind, day, time },
      }
    }),
  }
  data.messages[3]!.run = {
    input: 3,
    source: '本机事项统计',
    outcome: '待办概览',
    elapsed: 0,
    overview,
  }
  data.review = { ...structuredClone(overview), order: [1, 2] }
  data.memories = [tr('compareOptionsBeforeChangingCode'), tr('keepWednesdayEveningsFree')].map(
    (body, i) => ({
      id: i + 1,
      body,
      category: i === 0 ? 'memory' : 'user',
      message: null,
      usage: i === 0 ? 'always' : 'relevant',
    }),
  )
  data.patterns = [
    { id: 1, body: tr('onlyRetryFailedChecksAndKeepThe'), category: 'memory', evidence: [1] },
  ]
  return data
}
const next = (rows: { id: number }[]) => 1 + Math.max(0, ...rows.map((x) => x.id))
export function applyExample(db: Workspace, a: Action) {
  const now = Math.floor(Date.now() / 1000)
  // The walkthrough has no host to recompute a live order after an edit.
  if (
    ['create', 'edit', 'comment', 'date', 'acknowledge'].includes(a.kind) ||
    (a.kind === 'remove' && a.entity === 'date')
  )
    delete db.review
  switch (a.kind) {
    case 'acknowledge': {
      const date = db.dates.find((d) => d.id === a.id)
      if (date) date.acknowledged = true
      return a.id
    }
    case 'stop':
      db.pending = db.pending?.filter((r) => r.id !== a.id)
      return a.id
    case 'note': {
      const id = next(db.messages)
      db.messages.push({
        id,
        body: a.body,
        created: now,
        role: 'user',
        task: a.task ?? null,
        receipt: null,
        undone: false,
      })
      return id
    }
    case 'create': {
      const id = next(db.tasks)
      db.tasks.unshift({
        id,
        title: a.title,
        revision: 1,
        source: a.source,
        status: a.status ?? 'mine',
        updated: now,
        pinned: false,
        archived: false,
        description: a.description || '',
        space: a.space ?? null,
        parent: a.parent ?? null,
      })
      return id
    }
    case 'edit':
    case 'followup':
    case 'comment': {
      const t = db.tasks.find((t) => t.id === a.id)
      if (!t || t.revision !== a.revision) throw tr('thisTaskChangedTryAgain')
      t.revision++
      t.updated = now
      if (a.kind === 'followup') {
        t.followupPaused = a.paused
        return t.id
      }
      if (a.kind === 'comment') {
        const id = next(db.comments)
        db.comments.push({ id, task: t.id, body: a.body, created: now, role: 'user' })
        return id
      }
      t.properties = a.properties ?? t.properties
      t.checklist = a.checklist ?? t.checklist
      t.status = a.status
      t.title = a.title
      t.description = a.description ?? t.description
      t.pinned = a.pinned ?? t.pinned
      t.archived = a.archived ?? t.archived
      if (a.space != null) t.space = a.space || null
      return t.id
    }
    case 'importCalendar': {
      const { additions } = planImport(db.dates, a.events)
      for (const e of additions)
        db.dates.push({ ...e, id: next(db.dates), kind: '日程', task: null })
      return { count: additions.length, first: additions[0]?.day ?? null }
    }
    case 'document': {
      const id = next(db.docs)
      db.docs.unshift({
        id,
        kind: a.category,
        title: a.title,
        body: a.image || a.body,
        image: !!a.image,
        created: now,
        task: a.task,
      })
      return id
    }
    case 'space': {
      const id = a.id ?? next(db.spaces)
      db.spaces = db.spaces.filter((s) => s.id !== id).concat({ id, name: a.name })
      return id
    }
    case 'date': {
      const uid = db.dates.find((d) => d.id === a.id)?.uid
      const id = a.id ?? next(db.dates)
      db.dates = db.dates
        .filter((d) => d.id !== id)
        .concat({
          uid,
          id,
          title: a.title,
          day: a.day,
          time: a.time,
          kind: a.category,
          task: a.task,
        })
      return id
    }
    case 'learning':
      db.learning = a.enabled
      return 1
    case 'dismissPattern':
      db.patterns = db.patterns.filter((p) => p.id !== a.id)
      return a.id
    case 'memory': {
      const id = a.id ?? next(db.memories)
      db.memories = db.memories
        .filter((m) => m.id !== id)
        .concat({
          id,
          body: a.body,
          category: a.category ?? 'user',
          message: null,
          usage: a.usage ?? 'relevant',
        })
      return id
    }
    case 'remove': {
      if (a.entity === 'date') db.dates = db.dates.filter((d) => d.id !== a.id)
      else db.memories = db.memories.filter((m) => m.id !== a.id)
      return a.id
    }
    case 'undo':
      throw tr('demoModeCannotCreateModelReceipts')
  }
}
