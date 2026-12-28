// WebView2 can finish its initial navigation before Vue and IPC are ready.
// The host polls this expression. Start only once in the loaded application.
;(() => {
  if (window.__umiSmoke) return window.__umiSmoke
  if (!window.__TAURI_INTERNALS__ || !document.querySelector('#app .intro'))
    return 'waiting for umi'
  const stage = (value) => {
    window.__umiSmoke = value
  }
  stage('starting')
  async function run() {
    const wait = async (selector) => {
      stage('waiting for ' + selector)
      for (let i = 0; i < 180; i++) {
        const node = document.querySelector(selector)
        if (node) return node
        await new Promise((resolve) => setTimeout(resolve, 75))
      }
      throw Error(selector)
    }
    function fill(node, value) {
      node.value = value
      node.dispatchEvent(new Event('input', { bubbles: true }))
    }
    const click = async (selector) => {
      ;(await wait(selector)).click()
    }
    const wordmark = await wait('.intro .wordmark image')
    const brand = await wait('#nav .wordmark')
    const logo = new Image()
    logo.src = wordmark.getAttribute('href')
    await logo.decode()
    if (
      brand.getBoundingClientRect().width < 1 ||
      document.querySelectorAll('#app .umi-mark').length !== 1
    )
      throw Error('Expected a sidebar wordmark and one chat avatar')
    const title = await wait('#top .umi-soft[data-motion=idle]')
    const bar = document.querySelector('#top').getBoundingClientRect()
    const mark = title.getBoundingClientRect()
    if (
      Math.abs(bar.height - 53) > 1 ||
      Math.abs(mark.left + mark.width / 2 - bar.left - bar.width / 2) > 1 ||
      title.querySelectorAll('path[d]').length !== 3 ||
      document.querySelector('#top .date-link, #top .fold') ||
      mark.bottom > bar.bottom
    )
      throw Error('Window chrome: ' + JSON.stringify({ bar, mark }))
    await click('#top .alert-button')
    await click('.sheet .dhead button')
    await click('#nav [data-nav=tasks]')
    await click('.work .bar .primary')
    fill(await wait('dialog input'), 'umi test')
    await click('dialog [type=submit]:not(:disabled)')
    fill(await wait('dialog.detail textarea'), 'IPC round trip')
    await click('dialog.detail [type=submit]:not(:disabled)')
    await wait('.comment')
    stage('checking pending requests')
    const invoke = window.__TAURI_INTERNALS__.invoke
    const { tasks } = await invoke('workspace')
    const task = tasks[0].id
    const save = (action) => invoke('apply', { action })
    const input = await invoke('apply', {
      action: { kind: 'note', body: 'Temporary run' },
      schedule: true,
    })
    const [request] = await invoke('pending')
    if (request.input !== input || request.state !== 'queued') throw Error('Missing queued request')
    await save({ kind: 'stop', id: request.id, attempt: request.attempt })
    if ((await invoke('pending')).length) throw Error('Request not stopped')
    // An empty model is rejected locally before Ollama can open a socket.
    // Exercise the native IPC channel even when no providers are installed.
    stage('checking native phase events')
    const phases = []
    const callback = window.__TAURI_INTERNALS__.transformCallback((event) => {
      if ('message' in event) phases.push(event.message)
    })
    let rejected = false
    try {
      await invoke('respond', {
        id: input,
        provider: { type: 'ollama', model: '' },
        workers: [],
        progress: '__CHANNEL__:' + callback,
      })
    } catch {
      rejected = true
    }
    for (let i = 0; i < 40 && !phases.length; i++) await new Promise((r) => setTimeout(r, 25))
    window.__TAURI_INTERNALS__.unregisterCallback(callback)
    const [failed] = await invoke('pending')
    if (!rejected || phases.join() !== 'thinking' || failed?.state !== 'failed')
      throw Error(
        'Native phase channel or failure state: ' +
          JSON.stringify({ rejected, phases, state: failed?.state }),
      )
    await save({ kind: 'stop', id: failed.id, attempt: failed.attempt })
    stage('creating workspace records')
    const space = await save({ kind: 'space', name: 'Smoke' })
    await save({
      kind: 'date',
      day: '2028-02-29',
      time: '15:00',
      title: 'Test',
      category: '日程',
      task,
    })
    await save({ kind: 'document', title: 'Test', body: 'Text', category: '文档', task })
    await save({ kind: 'memory', category: 'memory', body: 'Smoke test' })
    await save({ kind: 'learning', enabled: false })
    const data = await invoke('workspace')
    if (
      data.learning !== false ||
      data.patterns.length !== 0 ||
      data.spaces[0].id !== space ||
      data.dates[0].task !== task ||
      data.docs[0].task !== task ||
      data.memories[0].category !== 'memory' ||
      data.memories[0].body !== 'Smoke test'
    )
      throw Error('Missing workspace entities')
    // The app has no connected provider. A mismatched binding MUST pause
    // without invoking a model. The native event should refresh the open detail.
    stage('submitting scheduled work')
    await invoke('job_command', {
      command: {
        kind: 'submit',
        task,
        body: 'Scheduled test',
        revision: data.tasks[0].revision,
        agent: '',
        due: null,
      },
      config: { main: { type: 'ollama', model: 'fixture' }, workers: [] },
    })
    await wait('.postbody small.line')
    // A queued job is visible before the scheduler checks its connection.
    stage('waiting for the scheduler to pause the job')
    let [job] = (await invoke('workspace')).jobs
    while (job.state === 'queued') {
      await new Promise((resolve) => setTimeout(resolve, 100))
      ;[job] = (await invoke('workspace')).jobs
    }
    if (job.state !== 'paused') throw Error('Unapproved job dispatch: ' + job.state)
    const select = await wait('dialog .status-control select:not(:disabled)')
    select.value = 'done'
    select.dispatchEvent(new Event('change', { bubbles: true }))
    stage('waiting for SQLite commit')
  }
  run().catch((error) => stage('FAIL: ' + window.__umiSmoke + ' — ' + String(error)))
  return window.__umiSmoke
})()
