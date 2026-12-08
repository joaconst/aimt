/* tslint:disable */
/* eslint-disable */

export class AimEngine {
    free(): void;
    [Symbol.dispose](): void;
    get_duration(): number;
    get_hud_state(): any;
    get_sensitivity(): number;
    /**
     * Initializes the WebGL2 renderer and Valorant 1:1 camera on the given `<canvas>` element ID.
     */
    constructor(canvas_id: string);
    /**
     * Renders the current scene without advancing game logic (used while paused/menu open).
     */
    render_idle(): void;
    reset_session(): void;
    resize(width: number, height: number): void;
    set_counter_strafe(enabled: boolean): void;
    /**
     * Sets the round length in seconds (clamped by the engine).
     */
    set_duration(seconds: number): void;
    set_mode(mode_id: string, counter_strafe_enabled: boolean): void;
    /**
     * Updates Valorant sensitivity directly without arbitrary scaling factors.
     */
    set_sensitivity(sensitivity: number): void;
    /**
     * Tints the targets (bots). Components are clamped to 0..1; the UI passes
     * the Valorant preset colour it picked.
     */
    set_target_color(r: number, g: number, b: number): void;
    start_session(): void;
    /**
     * Advances one frame: applies raw mouse deltas (dx, dy), steps A-D physics,
     * runs raycast/target logic, renders WebGL2 scene, and returns HUD + event flags.
     */
    tick(dt_sec: number, dx: number, dy: number, keys_mask: number, mouse_down: boolean, mouse_just_pressed: boolean): any;
}

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_aimengine_free: (a: number, b: number) => void;
    readonly aimengine_get_duration: (a: number) => number;
    readonly aimengine_get_hud_state: (a: number) => [number, number, number];
    readonly aimengine_get_sensitivity: (a: number) => number;
    readonly aimengine_new: (a: number, b: number) => [number, number, number];
    readonly aimengine_render_idle: (a: number) => void;
    readonly aimengine_reset_session: (a: number) => void;
    readonly aimengine_resize: (a: number, b: number, c: number) => void;
    readonly aimengine_set_counter_strafe: (a: number, b: number) => void;
    readonly aimengine_set_duration: (a: number, b: number) => void;
    readonly aimengine_set_mode: (a: number, b: number, c: number, d: number) => void;
    readonly aimengine_set_sensitivity: (a: number, b: number) => void;
    readonly aimengine_set_target_color: (a: number, b: number, c: number, d: number) => void;
    readonly aimengine_start_session: (a: number) => void;
    readonly aimengine_tick: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number, number];
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __externref_table_alloc: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_exn_store: (a: number) => void;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
