export type Values = Record<string, string>
export type Language =
  | 'auto'
  | 'ar'
  | 'en'
  | 'zh-CN'
  | 'zh-TW'
  | 'es'
  | 'pt-BR'
  | 'fr'
  | 'de'
  | 'ru'
  | 'it'
  | 'pl'
  | 'tr'
  | 'ko'
export type Tab = 'Play' | 'Setup' | 'Settings' | 'Mods' | 'Runtimes' | 'Tools' | 'Console'
/** `shaders`: the setup, which makes the program and the shaders. */
export type ProcessKind = 'play' | 'shaders'
export type SettingsTab = 'graphics' | 'upscaling' | 'keybinds' | 'advanced' | 'launcher' | 'game'
export type SprintMode = 'click' | 'hold' | 'tap' | 'holda'
export type PromptStyle = 'auto' | 'keys' | 'xbox' | 'playstation'
export type AutoCenterMode = 'auto' | 'off' | 'on'
export type LogFilter = 'all' | 'game' | 'shaders'
export type PresetId =
  | 'night-coast' | 'aurora' | 'ember' | 'deep-ocean' | 'neon-grid'
  | 'forest-mist' | 'carbon' | 'sakura-dusk' | 'glacier' | 'solar-flare'
  | 'moonlit-sea' | 'storm-front' | 'hearth-fire' | 'nebula' | 'rain-on-glass'
  | 'lava-flow' | 'golden-dunes' | 'liquid-chrome' | 'firefly-meadow' | 'coral-reef'
  | 'crystal-cave' | 'black-marble' | 'copper-circuit' | 'ink-smoke' | 'above-the-clouds'
export type BackendPresetId = 'ember' | 'obsidian' | 'paper' | 'zinc' | 'chalk'

export interface Paths {
  gameDir: string
  /** Where the launcher and the shared runtimes are; found at each start. */
  appDir: string
  dataDir: string
  cacheDir: string
  bindings: string
  modsDir: string
}

export interface LaunchOptions {
  console: string
  resolution: string
  skipIntro: boolean
  ownedAddons: string
  dlssPreset: string
  dlssInt8: string
  rt: string
  subrenderWorkers: number
  perfOverlay: boolean
  autoMinimize: boolean
  gameLanguage: string
  ultrawide: boolean
  disableNativeMods: boolean
  allowTearing: boolean
  weatherFix: boolean
  gpuCrashDiagnostics: boolean
  dsInput: 'auto' | 'native'
  dsTriggers: boolean
  dsTriggerStrength: string
  dsLightbar: string
  dsHaptics: boolean
  dstorageCacheGb: number | null
  translationBase: string
}

export interface Theme {
  preset: string
  colors: Values
}

export interface Config {
  paths: Paths
  launch: LaunchOptions
  theme: Theme
  language: Language
  /** The profile the game starts as (Tools > Profiles); its data folder is paths.dataDir. */
  profile: { id: string; name: string }
  /** Launch options of the methods not in use that have their own (`config.rs`). */
  methodLaunch?: Record<string, LaunchOptions>
}

export interface Definition {
  key: string
  label: string
  description: string
  choices: string[]
  defaultDetail: string | null
  advanced: boolean
  launchOnly: boolean
}

export interface Bootstrap {
  appVersion: string
  systemLanguage: string | null
  config: Config
  configPath: string
  defaultLaunch: LaunchOptions
  singleKeyActions: string[]
  baseSettings: BaseSettings
  notice: string | null
}

/** What VIbe offers (`bases::settings` in Rust). */
export interface BaseSettings {
  /** Its saves and settings within the data folder. */
  dataFolder: string
  /** Its settings.ini options. */
  definitions: Definition[]
  /** The shared runtimes it loads, by id. */
  runtimes: string[]
}

export interface UpdateInfo {
  currentVersion: string
  latestVersion: string
  updateAvailable: boolean
  releaseName: string
  releaseUrl: string
  notes: string
  assetUrl: string | null
  assetSize: number | null
  checksumsUrl: string | null
  source?: string
}

export interface UpdateProgress {
  stage: string
  message: string
  bytes: number
  total: number | null
}

export interface Hardware {
  gpu: string | null
  vendorId: number | null
  vramBytes: number | null
  logicalCores: number
  os: string
}

export interface ProcessStatus {
  kind: ProcessKind
  active: boolean
  message: string
  done: number | null
  total: number | null
  failed: boolean
  cancelled: boolean
  startupError: 'agility' | 'gameBuild' | null
}

export interface LogLine {
  source: string
  text: string
}

export interface StoredLogLine extends LogLine {
  category: 'game' | 'shaders'
  timestamp: string
}

export interface Package {
  id: string
  title: string
  detail: string
  folder: string
  status: 'Verified' | 'Installed' | 'Missing'
  missing: string[]
  mismatched: string[]
}

export interface RuntimeProgress {
  id: string
  message: string
  bytes: number
  total: number | null
}

export interface PathCheckState {
  state: 'ok' | 'missing' | 'optional' | 'error'
  detail: string
}

export interface LiveTelemetry {
  startedAt: number | null
  fps: number | null
  frameMs: number | null
  hasIntervalTotal?: boolean
}

export interface Bindings {
  /** bindings.ini `Enabled`; false when the user turned VIbe's mouse & keyboard off (e.g. for TrueKeys). Not editable in the UI, only round-tripped. */
  enabled: boolean
  sensitivity: number
  nativeAim: boolean
  aimSensitivity: number
  invertY: boolean
  menuMouse: boolean
  prompts: PromptStyle
  keyboardDriving: boolean
  vehicleAutoCenter: AutoCenterMode
  nativeActions: boolean
  wheelWeaponSwitch: boolean
  sprintMode: SprintMode
  keys: Record<string, string[]>
}

export interface BindingsPayload {
  path: string
  exists: boolean
  bindings: Bindings
}

export interface SetupCheck {
  id: string
  title: string
  status: 'ok' | 'warn' | 'bad' | 'info'
  detail: string
  fix?: string | null
  admin: boolean
  reboot: boolean
}

export interface SaveSource {
  dataDir: string
  label: string
  slots: number
  newest: number
}

/** The program and shaders made on this PC (`bases::view` in Rust). */
export interface ProgramView {
  /** The programs that came with the launcher are there. */
  available: boolean
  /** The program and the shaders are made, for the title as it is now. */
  ready: boolean
  folder: string
}
