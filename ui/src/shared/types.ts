export type WindowId = 'main' | 'equalizer' | 'playlist';

export interface VisibilityPayload {
  id: WindowId;
  visible: boolean;
}

export interface PlatformInfo {
  os: string;
  sessionType: string | null;
  isWayland: boolean;
  canPositionWindows: boolean;
}
