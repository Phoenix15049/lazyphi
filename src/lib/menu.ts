import { reactive, type Component } from "vue";

export interface MenuItem {
  label: string;
  icon?: Component;
  kbd?: string;
  danger?: boolean;
  disabled?: boolean;
  action: () => void;
}
export type MenuEntry = MenuItem | "sep" | { header: string };

export const menu = reactive({
  open: false,
  x: 0,
  y: 0,
  items: [] as MenuEntry[],
});

/** Open a context/dropdown menu at a viewport position (kept on screen). */
export function openMenu(x: number, y: number, items: MenuEntry[]) {
  menu.items = items;
  menu.x = x;
  menu.y = y;
  menu.open = true;
}

export function openMenuBelow(el: HTMLElement, items: MenuEntry[], alignRight = false) {
  const r = el.getBoundingClientRect();
  openMenu(alignRight ? r.right : r.left, r.bottom + 6, items);
  (menu as any).alignRight = alignRight;
}

export function closeMenu() {
  menu.open = false;
}
