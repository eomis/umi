// Only the data umi knows how to restore. Never enumerate arbitrary values
// (e.g. active provider, agents, CLI paths, secrets or legacy WebView data).
export type Preferences = Record<string, string>
export interface Preview {
  token: string
  created: number
  schema: number
  tasks: number
  docs: number
  dates: number
  messages: number
  drafts: number
}
export interface RestoreAPI {
  pending(): Promise<{ token: string; preferences: Preferences } | null>
  cancel(token: string, preferences: Preferences): Promise<void>
  prepare(
    token: string,
    preferences: Preferences,
  ): Promise<{ backup: string; preferences: Preferences }>
  commit(token: string, preferences: Preferences): Promise<void>
}

const portable =
  /^(?:name|avatar|language|layout|scope|recentPanel|recent|read|chat|thread|paper|quoteMessage|(?:draft|quote)\.[1-9]\d*)$/
export function collect(storage: Storage): Preferences {
  const result: Preferences = {}
  for (let i = 0; i < storage.length; i++) {
    const key = storage.key(i)
    if (!key?.startsWith('umi.') || !portable.test(key.slice(4))) continue
    const value = storage.getItem(key)
    if (value !== null) result[key.slice(4)] = value
  }
  return result
}

function equal(left: Preferences, right: Preferences) {
  return (
    Object.keys(left).length === Object.keys(right).length &&
    Object.entries(left).every(([key, value]) => right[key] === value)
  )
}

function replace(storage: Storage, next: Preferences) {
  if (Object.keys(next).some((key) => !portable.test(key))) throw 'preferences'
  // Remove the old set first to avoid temporarily doubling quota usage.
  for (const key of Object.keys(collect(storage))) storage.removeItem('umi.' + key)
  for (const [key, value] of Object.entries(next)) storage.setItem('umi.' + key, value)
  const actual = collect(storage)
  if (!equal(actual, next)) throw 'preferences'
  return actual
}

// Always run before mounting the app or starting the scheduler.
// Keep the native guard until the previous WebView state is verified.
export async function recover(api: RestoreAPI, storage?: Storage) {
  const pending = await api.pending()
  if (!pending) return false
  await api.cancel(pending.token, replace(storage ?? localStorage, pending.preferences))
  return true
}

export async function restore(api: RestoreAPI, storage: Storage, token: string) {
  const current = collect(storage)
  let saved = ''
  let writing = false
  let committing = false
  try {
    const prepared = await api.prepare(token, current)
    saved = prepared.backup
    if (!equal(collect(storage), current)) throw 'changed'
    writing = true
    const actual = replace(storage, prepared.preferences)
    committing = true
    await api.commit(token, actual)
    return saved
  } catch (error) {
    try {
      // The commit response may be lost. Check the durable transaction
      // outcome before changing storage again.
      const pending = await api.pending()
      if (committing && !pending) return saved
      if (pending?.token === token) {
        // A local edit while prepare() was running takes precedence.
        const previous = writing ? replace(storage, pending.preferences) : current
        await api.cancel(token, previous)
      }
    } catch {
      throw 'recovery'
    }
    throw typeof error === 'string' ? error : 'preferences'
  }
}
