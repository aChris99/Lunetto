import { getCurrentWindow } from '@tauri-apps/api/window';

const DIRECTIONS = [
  'North', 'South', 'East', 'West',
  'NorthEast', 'NorthWest', 'SouthEast', 'SouthWest',
] as const;

// The window is undecorated, so resizing is requested explicitly from the
// OS via edge and corner grips. Only the playlist window installs these.
export function installResizeGrips(): void {
  const win = getCurrentWindow();
  for (const direction of DIRECTIONS) {
    const grip = document.createElement('div');
    grip.className = `grip grip-${direction}`;
    grip.dataset.nodrag = '';
    grip.addEventListener('mousedown', (event) => {
      if (event.button !== 0) return;
      event.preventDefault();
      void win.startResizeDragging(direction);
    });
    document.body.appendChild(grip);
  }
}
