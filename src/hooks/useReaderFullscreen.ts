import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";

export function useReaderFullscreen(notify: (message: string) => void) {
  const [fullscreen, setFullscreen] = useState(false);
  async function toggle() {
    try {
      const win = getCurrentWindow();
      const next = !(await win.isFullscreen());
      await win.setFullscreen(next);
      setFullscreen(next);
    } catch {
      notify("Unable to change fullscreen mode.");
    }
  }
  useEffect(() => {
    let disposed = false;
    function sync() {
      void getCurrentWindow()
        .isFullscreen()
        .then((value) => {
          if (!disposed) setFullscreen(value);
        })
        .catch(() => {});
    }
    function onKey(event: KeyboardEvent) {
      if (
        event.key === "F11" ||
        (event.key === "Escape" && fullscreen && !event.defaultPrevented)
      ) {
        event.preventDefault();
        void toggle();
      }
    }
    sync();
    window.addEventListener("resize", sync);
    window.addEventListener("keydown", onKey);
    return () => {
      disposed = true;
      window.removeEventListener("resize", sync);
      window.removeEventListener("keydown", onKey);
    };
  }, [fullscreen]);
  return { fullscreen, toggle };
}
