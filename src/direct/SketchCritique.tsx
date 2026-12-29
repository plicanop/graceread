import { useState } from "react";
import { compareSketch, type CritiqueComparison, type SketchEdge, type SketchNode,
  type CleanReconstruction, type EdgeClassification, type NodeClassification } from "./critique";

const pins: Record<EdgeClassification | NodeClassification, string> = {
  aligned: "Aligned", reversedDependency: "Reversed", missingCoreConcept: "Missing",
  missingLink: "Missing", unsupportedAddition: "Unsupported", epistemicMismatch: "Certainty mismatch",
};
const steps = ["Your Sketch", "Critique Overlay", "Clean Reconstruction"];

function describe(model: CleanReconstruction) {
  const label = (id: string) => model.nodes.find(n => n.id === id)?.label ?? id;
  return [
    ...model.nodes.map(n => n.label + " · " + n.status),
    ...model.edges.map(e => label(e.from) + " → " + e.label + " → " + label(e.to) + " · " + e.status),
  ];
}

export function SketchCritique({edition, beat, close, send, full, hasConcepts}: {
  edition: string; beat: string; close: () => void; send: (text: string) => void; full: boolean;
  hasConcepts: boolean;
}) {
  const [nodes, setNodes] = useState<SketchNode[]>([]);
  const [edges, setEdges] = useState<SketchEdge[]>([]);
  const [model, setModel] = useState<CritiqueComparison>();
  const [step, setStep] = useState(0);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  async function compare() {
    if (model) return setStep(1);
    setBusy(true);
    setError("");
    try {
      const result = await compareSketch(edition, beat, {schemaVersion: 1, nodes, edges});
      if (result.overlay.beatId !== beat || result.reconstruction.beatId !== beat ||
          result.overlay.editionId !== edition || result.reconstruction.editionId !== edition) throw Error();
      setModel(result);
      setStep(1);
    } catch { setError("Could not compare this sketch. Check the concepts and links, then try again."); }
    finally { setBusy(false); }
  }
  const findings = model && [...model.overlay.nodeFindings, ...model.overlay.edgeFindings];
  const reconstruction = model && describe(model.reconstruction);
  const label = (id: string | null) => nodes.find(n => n.id === id)?.label ??
    model?.reconstruction.nodes.find(n => n.id === id)?.label ?? id;
  return <section className="sketch" aria-label="Sketch critique">
    <button autoFocus={!hasConcepts} onClick={close}>← Back to figure</button>
    <nav aria-label="Critique steps">
      {steps.map((name,i) => <button key={name} aria-current={step === i} disabled={busy ||
        (i === 1 && !nodes.length) || (i === 2 && !model)}
        onClick={() => i === 1 ? void compare() : setStep(i)}>{name}</button>)}
    </nav>
    {!hasConcepts && <p>This beat has no mapped concepts to compare. Choose a beat with a diagram to try a sketch.</p>}
    {hasConcepts && step === 0 && <fieldset disabled={busy}>
      <form onSubmit={e => {
        e.preventDefault();
        const input = e.currentTarget.querySelector("input")!;
        const name = input.value.trim();
        if (!name || nodes.some(n => n.label === name)) return;
        setNodes([...nodes, {id: crypto.randomUUID(), label: name}]);
        setError("");
        setModel(undefined);
        input.value = "";
        input.focus();
      }}>
        <input autoFocus aria-label="Concept" placeholder="Name a concept" maxLength={120} required />
        <button>Add node</button>
      </form>
      <div className="row">{nodes.map(n => <button key={n.id} onClick={() => {
        setNodes(nodes.filter(item => item !== n));
        setEdges(edges.filter(e => e.from !== n.id && e.to !== n.id));
        setModel(undefined);
      }}>{n.label} ×</button>)}</div>
      {nodes.length > 1 && <form onSubmit={e => {
        e.preventDefault();
        const data = new FormData(e.currentTarget);
        const from = String(data.get("from")), to = String(data.get("to"));
        const name = String(data.get("label")).trim();
        if (from === to || !name) return setError("Choose different endpoints and name their connection.");
        setEdges([...edges, {id: crypto.randomUUID(), from, to, label: name}]);
        setError("");
        setModel(undefined);
        e.currentTarget.querySelector("input")!.value = "";
      }}>
        {["from","to"].map((name,i) => <label key={name}>{name}
          <select name={name} defaultValue={nodes[i].id}>
            {nodes.map(n => <option key={n.id} value={n.id}>{n.label}</option>)}
          </select>
        </label>)}
        <input name="label" aria-label="Relationship" placeholder="Relationship" maxLength={120} required />
        <button>Add edge</button>
      </form>}
      {edges.map(e => <button key={e.id} onClick={() => {
        setEdges(edges.filter(item => item !== e)); setModel(undefined);
      }}>{label(e.from)} → {e.label} → {label(e.to)} ×</button>)}
      <button className="solid" disabled={!nodes.length} onClick={compare}>{busy ? "Comparing…" : "Compare sketch"}</button>
    </fieldset>}
    {step === 1 && findings && <>
      {!findings.length && <p>No comparisons are available for these concepts.</p>}
      {findings.map((finding,i) => <p key={i}>
        <small className="badge">{pins[finding.classification]}</small>{" "}
        {"userFrom" in finding && <>{label(finding.userFrom ?? finding.blueprintFrom)} → </>}
        {finding.label}
        {"userTo" in finding && <> → {label(finding.userTo ?? finding.blueprintTo)}</>}
        {" "}<small>{finding.sourceStatus} {finding.sourceAnchors.map(a => "p. " + a.page).join(", ")}</small>
      </p>)}
      <button className="solid" onClick={() => setStep(2)}>Clean Reconstruction →</button>
    </>}
    {step === 2 && reconstruction && <>
      {!reconstruction.length && <p>This beat has too little linked evidence for a reconstruction.</p>}
      {reconstruction.map((line,i) => <p key={i}>{line}</p>)}
      <button className="solid" disabled={full || !reconstruction.length}
        onClick={() => send(reconstruction.join("\n"))}>{full ? "Keep Card full" : "Send to Keep Card"}</button>
    </>}
    {error && <p role="alert">{error}</p>}
  </section>;
}
