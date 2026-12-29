import { useEffect, useRef, useState } from "react";
import { cachedPlateThumbnail, renderPlateThumbnail } from "./thumbnails";
import { render } from "./library";

export function PlatePreview({id}: {id: string}) {
  const [preview, setPreview] = useState(() => cachedPlateThumbnail(id));
  const slot = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (preview || !slot.current) return;
    let closed = false;
    const observer = new IntersectionObserver(([entry]) => {
      if (!entry.isIntersecting) return;
      observer.disconnect();
      void renderPlateThumbnail(id).then(result => {
        if (result && !closed) setPreview(result);
      }, () => {}); // The typographic plate remains usable without a render.
    }, {rootMargin: "160px"});
    observer.observe(slot.current);
    return () => { closed = true; observer.disconnect(); };
  }, [id, preview]);
  return preview ? <img className="plate-preview" alt="" src={preview.dataUrl} /> : <span ref={slot} />;
}

// Bound both decoded-page concurrency and the lifetime of miniature images.
const miniatures = new Map<string, string>();
let queue = Promise.resolve();
async function miniature(id: string, page: number) {
  const key = JSON.stringify([id, page]);
  const cached = miniatures.get(key);
  if (cached) return cached;
  const image = await createImageBitmap(await render(id, page, 0.25));
  try {
    const canvas = document.createElement("canvas");
    const scale = Math.min(1, 360 / Math.max(image.width, image.height));
    canvas.width = Math.max(1, Math.round(image.width * scale));
    canvas.height = Math.max(1, Math.round(image.height * scale));
    const context = canvas.getContext("2d");
    if (!context) throw Error();
    context.drawImage(image, 0, 0, canvas.width, canvas.height);
    const url = canvas.toDataURL();
    if (miniatures.size >= 64) miniatures.delete(miniatures.keys().next().value!);
    miniatures.set(key, url);
    return url;
  } finally {
    image.close();
  }
}

export function MiniPage({id, page}: {id: string; page: number}) {
  const slot = useRef<HTMLSpanElement>(null);
  const [url, setUrl] = useState("");
  useEffect(() => {
    const element = slot.current!;
    let visible = false;
    const observer = new IntersectionObserver(([entry]) => {
      visible = entry.isIntersecting;
      if (!visible) return setUrl("");
      queue = queue.then(async () => {
        if (!visible) return;
        const result = await miniature(id, page);
        if (visible) setUrl(result);
      }).catch(() => { if (visible) setUrl("failed"); });
    }, {root: element.closest(".page-index"), rootMargin: "120px"});
    observer.observe(element);
    return () => { visible = false; observer.disconnect(); };
  }, [id, page]);
  return <span className="miniature" ref={slot}>
    {url === "failed" ? "No preview" : url && <img alt="" src={url} />}
  </span>;
}
