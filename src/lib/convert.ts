// Turn a raw recording into editable steps (clicks, drags, keys, scrolls,
// waits). Mouse paths are simplified: the cursor jumps to each click.
import { newAction, type Action } from "./specs";
import { vkName } from "./keys";

type Ev = any[];

export function recordingToSteps(events: Ev[]): Action[] {
  const steps: Action[] = [];
  const n = events.length;
  const used = new Array(n).fill(false);
  let clock = 0;

  const emitWait = (t: number) => {
    const gap = (t - clock) * 1000;
    if (gap >= 5) steps.push(newAction("wait", { ms: Math.round(gap) }));
    clock = Math.max(clock, t);
  };
  const find = (from: number, kind: string, ok: (e: Ev) => boolean) => {
    for (let j = from + 1; j < n; j++) if (events[j][0] === kind && ok(events[j])) return j;
    return -1;
  };
  const onlyMovesBetween = (i: number, j: number) => {
    for (let k = i + 1; k < j; k++) if (!(events[k][0] === "m" || events[k][0] === "r" || used[k])) return false;
    return true;
  };

  for (let i = 0; i < n; i++) {
    const e = events[i];
    if (used[i] || e[0] === "m" || e[0] === "r") continue;
    const [kind, t] = e;
    if (kind === "d") {
      const [, , button, x, y] = e;
      const j = find(i, "u", (u) => u[2] === button);
      emitWait(t);
      if (j >= 0 && onlyMovesBetween(i, j)) {
        const u = events[j];
        const held = (u[1] - t) * 1000;
        const dist = Math.max(Math.abs(u[3] - x), Math.abs(u[4] - y));
        used[j] = true;
        if (dist > 4) {
          steps.push(newAction("drag", { button, x, y, x2: u[3], y2: u[4], move_ms: Math.round(held), curve: "linear", pause_ms: 0 }));
        } else if (held < 400) {
          // a quick second click at the same spot -> double click
          const k = find(j, "d", () => true);
          if (k >= 0 && events[k][2] === button && onlyMovesBetween(j, k) && events[k][1] - u[1] < 0.5 &&
              Math.max(Math.abs(events[k][3] - x), Math.abs(events[k][4] - y)) <= 4) {
            const k2 = find(k, "u", (uu) => uu[2] === button);
            if (k2 >= 0 && onlyMovesBetween(k, k2) && events[k2][1] - events[k][1] < 0.4) {
              used[k] = used[k2] = true;
              steps.push(newAction("click", { button, x, y, clicks: 2, hold_ms: Math.round(held), interval_ms: Math.round((events[k][1] - u[1]) * 1000) }));
              clock = events[k2][1];
              continue;
            }
          }
          steps.push(newAction("click", { button, x, y, hold_ms: Math.round(held) }));
        } else {
          steps.push(newAction("hold_mouse", { button, x, y, duration_ms: Math.round(held) }));
        }
        clock = u[1];
      } else {
        steps.push(newAction("mouse_down", { button, x, y }));
      }
    } else if (kind === "u") {
      emitWait(t);
      steps.push(newAction("mouse_up", { button: e[2], x: e[3], y: e[4] }));
    } else if (kind === "w") {
      emitWait(t);
      const [, , delta, horiz] = e;
      let count = 1;
      let last = t;
      for (let k = i + 1; k < n; k++) {
        const ek = events[k];
        if (ek[0] === "m" || ek[0] === "r") continue;
        if (ek[0] === "w" && ek[3] === horiz && ek[2] > 0 === delta > 0 && ek[1] - last < 0.4) {
          used[k] = true;
          count++;
          last = ek[1];
          continue;
        }
        break;
      }
      const direction = horiz ? (delta < 0 ? "left" : "right") : delta > 0 ? "up" : "down";
      steps.push(newAction("scroll", { direction, amount: count, interval_ms: count > 1 ? Math.round(((last - t) * 1000) / (count - 1)) : 30, target: "point", x: e[4], y: e[5] }));
      clock = last;
    } else if (kind === "kd") {
      const vk = e[2];
      const name = vkName(vk);
      const j = find(i, "ku", (u) => u[2] === vk);
      emitWait(t);
      let ok = j >= 0;
      if (ok) {
        for (let k = i + 1; k < j; k++) {
          const ek = events[k];
          if (!(ek[0] === "m" || ek[0] === "r" || used[k] || (ek[0] === "kd" && ek[2] === vk))) {
            ok = false;
            break;
          }
        }
      }
      if (ok) {
        for (let k = i + 1; k < j; k++) if (events[k][0] === "kd" && events[k][2] === vk) used[k] = true; // auto-repeat
        used[j] = true;
        const held = (events[j][1] - t) * 1000;
        steps.push(held >= 500 ? newAction("hold_key", { keys: name, duration_ms: Math.round(held) }) : newAction("key_press", { keys: name, hold_ms: Math.round(held) }));
        clock = events[j][1];
      } else {
        steps.push(newAction("key_down", { keys: name }));
      }
    } else if (kind === "ku") {
      emitWait(t);
      steps.push(newAction("key_up", { keys: vkName(e[2]) }));
    }
    used[i] = true;
  }
  return steps;
}
