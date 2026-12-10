import { getCurrentWindow } from '@tauri-apps/api/window';

// Anything that is not interactive moves the window. Mark regions that must not
// start a drag (lists, sliders, future skin controls) with `data-nodrag`.
const NO_DRAG = '[data-nodrag], button, input, select, textarea, a';

export function enableWindowDrag(root: HTMLElement = document.body): void {
  const win = getCurrentWindow();
  root.addEventListener('mousedown', (event) => {
    if (event.button !== 0) return;
    const target = event.target as HTMLElement | null;
    if (!target || target.closest(NO_DRAG)) return;
    event.preventDefault();
    void win.startDragging();
  });
}
