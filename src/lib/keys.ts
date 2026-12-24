// Key names <-> virtual keys (mirrors src-tauri/src/keys.rs).
const NAMED: [string, number][] = [
  ["backspace", 0x08], ["tab", 0x09], ["clear", 0x0c], ["enter", 0x0d], ["shift", 0x10], ["ctrl", 0x11], ["alt", 0x12],
  ["pause", 0x13], ["capslock", 0x14], ["esc", 0x1b], ["space", 0x20], ["pageup", 0x21], ["pagedown", 0x22],
  ["end", 0x23], ["home", 0x24], ["left", 0x25], ["up", 0x26], ["right", 0x27], ["down", 0x28],
  ["printscreen", 0x2c], ["insert", 0x2d], ["delete", 0x2e], ["win", 0x5b], ["lwin", 0x5b], ["rwin", 0x5c], ["menu", 0x5d],
  ["num0", 0x60], ["num1", 0x61], ["num2", 0x62], ["num3", 0x63], ["num4", 0x64], ["num5", 0x65], ["num6", 0x66],
  ["num7", 0x67], ["num8", 0x68], ["num9", 0x69], ["num*", 0x6a], ["num+", 0x6b], ["num-", 0x6d], ["num.", 0x6e], ["num/", 0x6f],
  ["numlock", 0x90], ["scrolllock", 0x91], ["lshift", 0xa0], ["rshift", 0xa1], ["lctrl", 0xa2], ["rctrl", 0xa3],
  ["lalt", 0xa4], ["ralt", 0xa5], ["browserback", 0xa6], ["browserforward", 0xa7], ["volumemute", 0xad],
  ["volumedown", 0xae], ["volumeup", 0xaf], ["nexttrack", 0xb0], ["prevtrack", 0xb1], ["mediastop", 0xb2], ["playpause", 0xb3],
  [";", 0xba], ["=", 0xbb], [",", 0xbc], ["-", 0xbd], [".", 0xbe], ["/", 0xbf], ["`", 0xc0], ["[", 0xdb], ["\\", 0xdc], ["]", 0xdd], ["'", 0xde],
];
for (let i = 0; i < 26; i++) NAMED.push([String.fromCharCode(97 + i), 0x41 + i]);
for (let i = 0; i < 10; i++) NAMED.push([String(i), 0x30 + i]);
for (let i = 1; i <= 24; i++) NAMED.push([`f${i}`, 0x6f + i]);

const ALIASES: Record<string, string> = {
  control: "ctrl", escape: "esc", return: "enter", del: "delete", ins: "insert", pgup: "pageup", pgdn: "pagedown",
  windows: "win", cmd: "win", plus: "=", minus: "-", comma: ",", period: ".", slash: "/", apps: "menu", caps: "capslock",
};

const BY_NAME = new Map(NAMED);
const BY_VK = new Map<number, string>();
for (const [n, v] of NAMED) if (!BY_VK.has(v)) BY_VK.set(v, n);
for (const [v, n] of [[0x5b, "win"], [0xa0, "lshift"], [0xa1, "rshift"], [0xa2, "lctrl"], [0xa3, "rctrl"], [0xa4, "lalt"], [0xa5, "ralt"]] as [number, string][])
  BY_VK.set(v, n);

export function vkName(vk: number): string {
  return BY_VK.get(vk) ?? `vk${vk.toString(16).padStart(2, "0")}`;
}

function known(part: string): boolean {
  const n = ALIASES[part] ?? part;
  return BY_NAME.has(n) || /^vk[0-9a-f]{1,4}$/.test(n) || part === "+";
}

export function splitCombo(text: string): string[] {
  const parts: string[] = [];
  let buf = "";
  for (const ch of text.trim().toLowerCase()) {
    if (ch === "+" && buf) {
      parts.push(buf);
      buf = "";
    } else buf += ch;
  }
  if (buf) parts.push(buf);
  return parts;
}

/** Error message, or null when the combo is valid. */
export function comboError(text: string): string | null {
  const parts = splitCombo(text);
  if (!parts.length) return "Empty";
  const bad = parts.find((p) => !known(p));
  return bad ? `Unknown key “${bad}”` : null;
}

/** A hotkey is one key, optionally with modifiers. */
export function hotkeyError(combo: string): string | null {
  const mods = /^[lr]?(ctrl|alt|shift|win)$/;
  return splitCombo(combo).filter((p) => !mods.test(p)).length > 1 ? "Use one key, optionally with Ctrl, Alt, Shift or Win" : null;
}

const PRETTY: Record<string, string> = {
  ctrl: "Ctrl", lctrl: "LCtrl", rctrl: "RCtrl", shift: "Shift", lshift: "LShift", rshift: "RShift", alt: "Alt", lalt: "LAlt",
  ralt: "RAlt", win: "Win", enter: "Enter", esc: "Esc", space: "Space", backspace: "⌫", tab: "Tab", delete: "Del",
  up: "↑", down: "↓", left: "←", right: "→", pageup: "PgUp", pagedown: "PgDn", capslock: "Caps",
};

/** Display labels for a combo, e.g. "ctrl+shift+s" -> ["Ctrl", "Shift", "S"]. */
export function comboLabels(text: string): string[] {
  return splitCombo(text).map((p) => PRETTY[p] ?? (p.length === 1 ? p.toUpperCase() : p.charAt(0).toUpperCase() + p.slice(1)));
}
