import { invoke, isTauri } from '@tauri-apps/api/core';
import type { CommandArgs, CommandName, CommandResult } from './types';

/**
 * Inside the app every command goes to the Rust backend. The mock serves the UI in a plain
 * browser (`pnpm dev:ui`), where Tauri IPC does not exist; `VITE_API_MOCK=1` forces it inside
 * the app too, e.g. to work on the UI offline.
 */
const useMock = import.meta.env.VITE_API_MOCK === '1' || !isTauri();

export async function call<C extends CommandName>(
  command: C,
  args: CommandArgs<C>,
): Promise<CommandResult<C>> {
  if (useMock) {
    // Loaded on demand, so the mock and its fixtures stay out of the app's startup path.
    const { mockCommands } = await import('./mock');
    return mockCommands[command](args);
  }
  return invoke<CommandResult<C>>(command, args);
}
