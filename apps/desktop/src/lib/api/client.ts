import { invoke, isTauri } from '@tauri-apps/api/core';
import type { CommandArgs, CommandName, CommandResult } from './types';

/**
 * The mock serves the UI in a plain browser (`pnpm --filter @ow-meta/desktop dev`), where
 * Tauri IPC does not exist. `VITE_API_MOCK=1` forces it inside the app as well, until the
 * backend implements every command (task 3.1).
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
