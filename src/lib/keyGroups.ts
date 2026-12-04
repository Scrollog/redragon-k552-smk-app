// Groups of keys that can be painted at once, by the place of the key and not by what it does.
import type { Key } from "./bindings/Key";

const listed = {
  letters: "q w e r t y u i o p a s d f g h j k l cedilla z x c v b n m",
  numbers: "1 2 3 4 5 6 7 8 9 0",
  function: "f1 f2 f3 f4 f5 f6 f7 f8 f9 f10 f11 f12",
  modifiers: "shift_left shift_right ctrl_left ctrl_right win_left alt_left alt_gr fn menu caps_lock tab",
  navigation: "print_screen scroll_lock pause insert home page_up delete end page_down",
  arrows: "up down left right",
  wasd: "w a s d",
};

export const keyGroups = Object.entries(listed).map(([id, keys]) => ({ id: id as keyof typeof listed, keys: keys.split(" ") }));

export const allKeys = (layout: Key[]) => layout.map((k) => k.id);
