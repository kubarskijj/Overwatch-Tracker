/// <reference types="svelte" />
/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** "1" forces the lib/api mock inside the Tauri app (see lib/api/client.ts). */
  readonly VITE_API_MOCK?: string;
}
