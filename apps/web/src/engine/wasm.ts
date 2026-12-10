// Loads the zero-dependency wasm module and wraps the C ABI in a typed API.
// No wasm-bindgen, no glue codegen: we read exported pointers straight out of
// linear memory.

export interface EngineApi {
  memory: WebAssembly.Memory
  /** create a fresh world */
  newEngine(seed: bigint): number
  freeEngine(ptr: number): void
  tick(ptr: number, n: number): number
  god(ptr: number, tool: number, x: number, y: number, r: number, arg: number): void
  frameLen(ptr: number): number
  framePtr(): number
  terrainLen(ptr: number): number
  terrainPtr(): number
  statsLen(ptr: number): number
  statsPtr(): number
  detailLen(ptr: number, id: number): number
  detailPtr(): number
  saveLen(ptr: number): number
  savePtr(): number
  load(dataPtr: number, len: number): number
  fingerprint(ptr: number): bigint
  pop(ptr: number): number
}

export interface EngineHandle {
  api: EngineApi
  ptr: number
}

let apiPromise: Promise<EngineApi> | null = null

export function loadApi(): Promise<EngineApi> {
  if (apiPromise) return apiPromise
  apiPromise = (async () => {
    const res = await fetch('/civ-engine.wasm')
    const bytes = await res.arrayBuffer()
    const { instance } = await WebAssembly.instantiate(bytes, {})
    const e = instance.exports as unknown as EngineApi & Record<string, WebAssembly.ExportValue>
    // sanity: the ABI we expect
    for (const fn of ['engine_new', 'engine_tick', 'engine_frame_len']) {
      if (typeof e[fn] !== 'function') throw new Error(`wasm missing export ${fn}`)
    }
    const api: EngineApi = {
      memory: e.memory,
      newEngine: (seed: bigint) => (e.engine_new as CallableFunction)(seed) as number,
      freeEngine: (ptr: number) => (e.engine_free as CallableFunction)(ptr),
      tick: (ptr: number, n: number) => (e.engine_tick as CallableFunction)(ptr, n) as number,
      god: (ptr: number, tool: number, x: number, y: number, r: number, arg: number) =>
        (e.engine_god as CallableFunction)(ptr, tool, x, y, r, arg) as void,
      frameLen: (ptr: number) => (e.engine_frame_len as CallableFunction)(ptr) as number,
      framePtr: () => (e.engine_frame_ptr as CallableFunction)() as number,
      terrainLen: (ptr: number) => (e.engine_terrain_len as CallableFunction)(ptr) as number,
      terrainPtr: () => (e.engine_terrain_ptr as CallableFunction)() as number,
      statsLen: (ptr: number) => (e.engine_stats_len as CallableFunction)(ptr) as number,
      statsPtr: () => (e.engine_stats_ptr as CallableFunction)() as number,
      detailLen: (ptr: number, id: number) =>
        (e.engine_detail_len as CallableFunction)(ptr, id) as number,
      detailPtr: () => (e.engine_detail_ptr as CallableFunction)() as number,
      saveLen: (ptr: number) => (e.engine_save_len as CallableFunction)(ptr) as number,
      savePtr: () => (e.engine_save_ptr as CallableFunction)() as number,
      load: (dataPtr: number, len: number) =>
        (e.engine_load as CallableFunction)(dataPtr, len) as number,
      fingerprint: (ptr: number) =>
        BigInt((e.engine_fingerprint as CallableFunction)(ptr) as bigint),
      pop: (ptr: number) => (e.engine_pop as CallableFunction)(ptr) as number,
    }
    return api
  })()
  return apiPromise
}

/** Read a fresh snapshot of an exported buffer. Call right after the matching `_len`. */
export function readBuf(api: EngineApi, ptr: number, len: number): Uint8Array {
  return new Uint8Array(api.memory.buffer, ptr, len)
}

export function readString(api: EngineApi, ptr: number, len: number): string {
  const bytes = readBuf(api, ptr, len)
  const out = new TextDecoder('utf-8').decode(bytes)
  return out
}

/** Allocate scratch memory inside wasm linear memory for loading saves. */
export function writeScratch(
  api: EngineApi,
  bytes: Uint8Array,
): { ptr: number } {
  // Grow by pages until we can hold the data, then write at the current top.
  const page = 65536
  const need = bytes.length
  while (api.memory.buffer.byteLength < need + 65536) {
    api.memory.grow(1)
  }
  // use the end of memory as scratch space (engine never allocates that far
  // during load; it copies everything before the next tick)
  const ptr = api.memory.buffer.byteLength - need - 8
  new Uint8Array(api.memory.buffer, ptr, need).set(bytes)
  return { ptr }
}

export class Engine {
  api: EngineApi
  ptr: number

  constructor(api: EngineApi, ptr: number) {
    this.api = api
    this.ptr = ptr
  }

  static async create(seed: number): Promise<Engine> {
    const api = await loadApi()
    const ptr = api.newEngine(BigInt(seed >>> 0))
    if (!ptr) throw new Error('engine_new failed')
    return new Engine(api, ptr)
  }

  static async fromSave(bytes: Uint8Array): Promise<Engine | null> {
    const api = await loadApi()
    const { ptr } = writeScratch(api, bytes)
    const e = api.load(ptr, bytes.length)
    if (!e) return null
    return new Engine(api, e)
  }

  tick(n: number): number {
    return this.api.tick(this.ptr, n)
  }

  god(tool: number, x: number, y: number, r: number, arg = 0): void {
    this.api.god(this.ptr, tool, x, y, r, arg)
  }

  /** Binary render frame; must be copied out before any further call. */
  frame(): Uint8Array {
    const len = this.api.frameLen(this.ptr)
    return readBuf(this.api, this.api.framePtr(), len).slice()
  }

  terrain(): Uint8Array {
    const len = this.api.terrainLen(this.ptr)
    return readBuf(this.api, this.api.terrainPtr(), len).slice()
  }

  statsJson(): string {
    const len = this.api.statsLen(this.ptr)
    return readString(this.api, this.api.statsPtr(), len)
  }

  detailJson(agentId: number): string {
    const len = this.api.detailLen(this.ptr, agentId)
    return readString(this.api, this.api.detailPtr(), len)
  }

  save(): Uint8Array {
    const len = this.api.saveLen(this.ptr)
    return readBuf(this.api, this.api.savePtr(), len).slice()
  }

  fingerprint(): bigint {
    return this.api.fingerprint(this.ptr)
  }

  pop(): number {
    return this.api.pop(this.ptr)
  }

  free(): void {
    this.api.freeEngine(this.ptr)
    this.ptr = 0
  }
}
