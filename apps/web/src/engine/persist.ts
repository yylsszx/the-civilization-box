// IndexedDB persistence for bit-exact engine saves (Adam moments and forward
// caches included), plus metadata.

const DB_NAME = 'civbox'
const STORE = 'saves'
const META = 'meta'

export interface SaveMeta {
  tick: number
  seed: number
  date: number
  size: number
  fingerprint: string
}

export interface SaveRecord {
  id: 'auto' | string
  data: ArrayBuffer
  tick: number
  seed: number
  date: number
  size: number
  fingerprint: string
}

function openDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const req = indexedDB.open(DB_NAME, 1)
    req.onupgradeneeded = () => {
      const db = req.result
      if (!db.objectStoreNames.contains(STORE)) {
        db.createObjectStore(STORE, { keyPath: 'id' })
      }
      if (!db.objectStoreNames.contains(META)) {
        db.createObjectStore(META)
      }
    }
    req.onsuccess = () => resolve(req.result)
    req.onerror = () => reject(req.error)
  })
}

export async function putSave(id: 'auto' | string, data: Uint8Array, meta: Omit<SaveMeta, 'size' | 'date'>): Promise<void> {
  const db = await openDb()
  await new Promise<void>((resolve, reject) => {
    const tx = db.transaction(STORE, 'readwrite')
    const rec: SaveRecord = {
      id,
      data: data.slice().buffer,
      tick: meta.tick,
      seed: meta.seed,
      date: Date.now(),
      size: data.byteLength,
      fingerprint: meta.fingerprint,
    }
    tx.objectStore(STORE).put(rec)
    tx.oncomplete = () => resolve()
    tx.onerror = () => reject(tx.error)
  })
  db.close()
}

export async function getSave(id: 'auto' | string): Promise<Uint8Array | null> {
  const db = await openDb()
  const out = await new Promise<Uint8Array | null>((resolve, reject) => {
    const tx = db.transaction(STORE, 'readonly')
    const req = tx.objectStore(STORE).get(id)
    req.onsuccess = () => {
      const rec = req.result as SaveRecord | undefined
      resolve(rec ? new Uint8Array(rec.data) : null)
    }
    req.onerror = () => reject(req.error)
  })
  db.close()
  return out
}

export async function listSaves(): Promise<SaveRecord[]> {
  const db = await openDb()
  const out = await new Promise<SaveRecord[]>((resolve, reject) => {
    const tx = db.transaction(STORE, 'readonly')
    const req = tx.objectStore(STORE).getAll()
    req.onsuccess = () => resolve((req.result as SaveRecord[]).sort((a, b) => b.date - a.date))
    req.onerror = () => reject(req.error)
  })
  db.close()
  return out
}

export async function clearSaves(): Promise<void> {
  const db = await openDb()
  await new Promise<void>((resolve, reject) => {
    const tx = db.transaction(STORE, 'readwrite')
    tx.objectStore(STORE).clear()
    tx.oncomplete = () => resolve()
    tx.onerror = () => reject(tx.error)
  })
  db.close()
}

const META_KEY = 'meta:flags'

export async function getFlags(): Promise<Record<string, unknown>> {
  const db = await openDb()
  const out = await new Promise<Record<string, unknown>>((resolve, reject) => {
    const tx = db.transaction(META, 'readonly')
    const req = tx.objectStore(META).getAllKeys()
    const req2 = tx.objectStore(META).getAll()
    let keys: IDBValidKey[] = []
    let values: unknown[] = []
    let done = 0
    const finish = () => {
      if (++done < 2) return
      const obj: Record<string, unknown> = {}
      keys.forEach((k, i) => (obj[String(k)] = values[i]))
      resolve(obj)
    }
    req.onsuccess = () => {
      keys = req.result
      finish()
    }
    req2.onsuccess = () => {
      values = req2.result
      finish()
    }
    ;(req as IDBRequest).onerror = () => reject(req.error)
  })
  db.close()
  return out
}

export function saveFlag(key: string, value: boolean | string | number): void {
  openDb().then((db) => {
    const tx = db.transaction(META, 'readwrite')
    tx.objectStore(META).put(value, key)
    tx.oncomplete = () => db.close()
  })
}
