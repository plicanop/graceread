import { useEffect, useRef, useState } from "react";
import type { Source } from "./library";

const storageKey = "graceread.desk.categories.v1";
const all = "All Works";
type Category = { name: string; ids: string[] };
type Settings = { active: string; categories: Category[] };

function load(): Settings {
  const data = localStorage.getItem(storageKey);
  if (!data) return { active: all, categories: [] };
  const settings: Settings = JSON.parse(data);
  if (!Array.isArray(settings.categories) || !settings.categories.every(c =>
    typeof c.name === "string" && c.name.trim() && c.name !== all &&
    Array.isArray(c.ids) && c.ids.every(id => typeof id === "string"))) throw Error();
  if (!settings.categories.some(c => c.name === settings.active)) settings.active = all;
  return settings;
}

export function useCategories() {
  const [saved, setSaved] = useState(() => {
    try { return load(); } catch { return null; }
  });
  const [error, setError] = useState("");
  const { active, categories } = saved ?? {active: all, categories: []};
  const names = [all, ...categories.map(c => c.name)];
  const current = categories.find(c => c.name === active);
  const members = current && new Set(current.ids);

  function save(settings: Settings) {
    if (!saved) return false;
    try {
      localStorage.setItem(storageKey, JSON.stringify(settings));
      setSaved(settings);
      setError("");
      return true;
    } catch {
      setError("Could not save Desk categories on this device.");
      return false;
    }
  }
  function step(delta: number) {
    save({active: names[(names.indexOf(active) + delta + names.length) % names.length], categories});
  }
  return {active, members, categories, step, save,
    error: saved ? error : "Could not read Desk categories. Your works are still available."};
}

export function CategoryEditor({desk, documents, close}: {
  desk: ReturnType<typeof useCategories>;
  documents: Source[];
  close: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [list, setList] = useState(desk.categories);
  const [index, setIndex] = useState(() => Math.max(0, list.findIndex(c => c.name === desk.active)));
  const [name, setName] = useState("");
  const category = list[index];
  useEffect(() => {
    const el = dialog.current!;
    el.showModal();
    return () => el.close();
  }, []);
  function change(next: Category) {
    setList(list.map((item, i) => i === index ? next : item));
  }
  const names = [all, ...list.map(c => c.name.trim())].map(value => value.toLocaleLowerCase());
  const valid = names.every(Boolean) && new Set(names).size === names.length;
  return <dialog className="category-editor" ref={dialog} aria-labelledby="customize-title"
    onCancel={e => { e.preventDefault(); close(); }}>
    <div className="row">
      <h2 id="customize-title">Customize Desk</h2>
      <button aria-label="Cancel changes" onClick={close}>×</button>
    </div>
    <form className="row" onSubmit={e => {
      e.preventDefault();
      setList([...list, {name: name.trim(), ids: []}]);
      setIndex(list.length);
      setName("");
    }}>
      <input value={name} maxLength={60} aria-label="New category" placeholder="New category"
        onChange={e => setName(e.target.value)} />
      <button type="submit" disabled={!name.trim() || names.includes(name.trim().toLocaleLowerCase())}>+ Create</button>
    </form>
    {category && <>
      <div className="row">
        <select aria-label="Edit category" value={index} onChange={e => setIndex(Number(e.target.value))}>
          {list.map((item,i) => <option key={i} value={i}>{item.name || "Untitled"} · {item.ids.length}</option>)}
        </select>
        <button onClick={() => {
          setList(list.filter((_,i) => i !== index));
          setIndex(Math.max(0,index - 1));
        }}>Delete category</button>
      </div>
      <label className="row">Name
        <input value={category.name} maxLength={60} onChange={e => change({...category, name: e.target.value})} />
      </label>
      {!valid && <p role="alert">Choose a unique, nonempty name for each category.</p>}
      <strong>Works in this category</strong>
      <div className="assignments">
        {documents.map(doc => <label key={doc.id}>
          <input type="checkbox" checked={category.ids.includes(doc.id)}
            onChange={e => change({...category, ids: e.target.checked ?
              [...category.ids, doc.id] : category.ids.filter(id => id !== doc.id)})} />
          {doc.title}
        </label>)}
      </div>
    </>}
    <small>Works can belong to several categories. Deleting a category keeps every work in Library.</small>
    {desk.error && <p role="alert">{desk.error}</p>}
    <div className="actions">
      <button onClick={close}>Cancel</button>
      <button className="solid" disabled={!valid || !!name.trim()} onClick={() => {
        if (desk.save({active: category?.name.trim() ?? all, categories: list.map(c => ({...c, name: c.name.trim()}))})) close();
      }}>Save changes</button>
    </div>
  </dialog>;
}
