// Single place where the frontend talks to the Rust backend.
// The backend owns all state; windows only send requests and listen to events.
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { PlatformInfo, VisibilityPayload, WindowId } from './types';

export const ipc = {
  getWindowVisibility: () => invoke<VisibilityPayload[]>('get_window_visibility'),
  setWindowVisible: (id: WindowId, visible: boolean) => invoke<void>('set_window_visible', { id, visible }),
  toggleWindow: (id: WindowId) => invoke<boolean>('toggle_window', { id }),
  quitApp: () => invoke<void>('quit_app'),
  getPlatformInfo: () => invoke<PlatformInfo>('get_platform_info'),
};

export function onWindowVisibility(cb: (payload: VisibilityPayload) => void): Promise<UnlistenFn> {
  return listen<VisibilityPayload>('window-visibility', (event) => cb(event.payload));
}
