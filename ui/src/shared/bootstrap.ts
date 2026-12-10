import { getCurrentWindow } from '@tauri-apps/api/window';
import { enableWindowDrag } from './drag';
import { ipc, onWindowVisibility } from './ipc';
import type { WindowId } from './types';

export async function bootstrap(self: WindowId): Promise<void> {
  document.documentElement.dataset.window = self;
  document.addEventListener('contextmenu', (event) => event.preventDefault());

  enableWindowDrag();
  wireActions(self);

  await onWindowVisibility(({ id, visible }) => setToggleState(id, visible));
  for (const { id, visible } of await ipc.getWindowVisibility()) setToggleState(id, visible);

  await startDiagnostics();
}

function wireActions(self: WindowId): void {
  document.addEventListener('click', (event) => {
    const el = (event.target as HTMLElement | null)?.closest<HTMLElement>('[data-action]');
    if (!el) return;
    const action = el.dataset.action ?? '';
    if (action === 'quit') void ipc.quitApp();
    else if (action === 'hide-self') void ipc.setWindowVisible(self, false);
    else if (action.startsWith('toggle:')) void ipc.toggleWindow(action.slice('toggle:'.length) as WindowId);
  });
}

function setToggleState(id: WindowId, visible: boolean): void {
  document
    .querySelectorAll<HTMLElement>(`[data-action="toggle:${id}"]`)
    .forEach((el) => el.setAttribute('aria-pressed', String(visible)));
}

// Phase 1 diagnostics: lets you confirm sizes, DPI scale and position by eye.
// Remove together with the #hud elements once the skin renderer exists.
async function startDiagnostics(): Promise<void> {
  const hud = document.getElementById('hud');
  if (!hud) return;
  const win = getCurrentWindow();
  const platform = await ipc.getPlatformInfo();

  const render = async () => {
    const [scale, inner, pos] = await Promise.all([win.scaleFactor(), win.innerSize(), win.outerPosition()]);
    const logical = inner.toLogical(scale);
    const lines = [
      `size   ${Math.round(logical.width)} x ${Math.round(logical.height)} logical`,
      `scale  ${scale}`,
      `pos    ${pos.x}, ${pos.y} physical`,
      `os     ${platform.os}${platform.sessionType ? ` (${platform.sessionType})` : ''}`,
    ];
    if (!platform.canPositionWindows) lines.push('native Wayland: window placement is up to the compositor');
    hud.textContent = lines.join('\n');
  };

  await render();
  await win.onResized(render);
  await win.onMoved(render);
  await win.onScaleChanged(render);
}
