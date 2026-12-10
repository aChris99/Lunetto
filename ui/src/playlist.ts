import { bootstrap } from './shared/bootstrap';
import { installResizeGrips } from './shared/resize';

const ROW_HEIGHT = 18; // placeholder; the real value will come from the skin layout

void bootstrap('playlist');
installResizeGrips();

// Proves the layout follows the window: the list area reports how many rows fit.
const list = document.getElementById('list');
const capacity = document.getElementById('capacity');
if (list && capacity) {
  new ResizeObserver(() => {
    capacity.textContent = `${Math.floor(list.clientHeight / ROW_HEIGHT)} rows would fit`;
  }).observe(list);
}
