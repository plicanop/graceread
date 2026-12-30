import type { PreparedBeat } from "./readingState";
import type { Cite } from "./VisualStage";
import { useState } from "react";
import { isWebDemoMode } from "./webDemo";
import { completeStep } from "./demo/demoState";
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

export function SketchCritique({edition, snapshot, send, full, cite}: {
  edition: string; snapshot: PreparedBeat; send: (text: string) => void; full: boolean; cite: Cite;
}) {
  const {beat: {id: beat}, nodes: concepts, edges: links} = snapshot;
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
      if (isWebDemoMode()) completeStep("understanding");
    } catch { setError("Could not compare this sketch. Check the concepts and links, then try again."); }
    finally { setBusy(false); }
  }
  const findings = model && [...model.overlay.nodeFindings, ...model.overlay.edgeFindings];
  const reconstruction = model && describe(model.reconstruction);
  const label = (id: string | null) => nodes.find(n => n.id === id)?.label ??
    model?.reconstruction.nodes.find(n => n.id === id)?.label ?? id;
  const hasNode = (name: string) => nodes.some(n => n.label.toLowerCase() === name.toLowerCase());
  function edited() {
    setError("");
    setModel(undefined);
  }
  function addNode(name: string) {
    if (!name || hasNode(name)) {
      setError("Give each concept a distinct name.");
      return false;
    }
    setNodes([...nodes, {id: crypto.randomUUID(), label: name}]);
    edited();
    return true;
  }

  return <section className="sketch" aria-label="Sketch critique">
    <div className="eyebrow">Test your understanding</div>
    <nav aria-label="Critique steps">
      {steps.map((name,i) => {
        const prerequisite = i === 1 && !nodes.length ? "Add at least one concept in Your Sketch first."
          : i === 2 && !model ? "Compare your sketch first." : "";
        return <button key={name} aria-current={step === i ? "step" : undefined}
          disabled={busy || !!prerequisite} title={prerequisite || undefined}
          onClick={() => i === 1 ? void compare() : setStep(i)}>{i + 1}. {name}</button>;
      })}
    </nav>
    {!concepts.length ? <p>This beat has no mapped concepts to compare. Choose a beat with a diagram.</p> :
      !links.length && <p className="sketch-hint">This beat maps concepts without verified arrows.
        Compare the concepts alone. An unsupported arrow may still be possible.</p>}
    {!!concepts.length && step === 0 && <fieldset disabled={busy}>
      <h3>Build your sketch</h3>
      {isWebDemoMode() ? <p>Choose two concepts, then name the arrow between them. This sample checks names and arrow direction against the diagram. Try its exact labels first.</p> :
        <p>Test your understanding: add the concepts and links you recall in your own words, then compare them with the edition. Partial sketches are welcome.</p>}
      <div className="sketch-chips">
        {concepts.filter(n => !hasNode(n.label)).slice(0, 6).map(n =>
          <button key={n.id} onClick={() => addNode(n.label)}>+ {n.label}</button>)}
      </div>
      <form onSubmit={event => {
        event.preventDefault();
        const input = event.currentTarget.querySelector("input")!;
        if (addNode(input.value.trim())) input.value = "";
        input.focus();
      }}>
        <input aria-label="Concept" placeholder="Name a concept" maxLength={120} required />
        <button>Add node</button>
      </form>
      {!!nodes.length && <div className="sketch-chips chosen">
        {nodes.map(n => <button key={n.id} aria-label={"Remove " + n.label} onClick={() => {
          setNodes(nodes.filter(item => item !== n));
          setEdges(edges.filter(e => e.from !== n.id && e.to !== n.id));
          edited();
        }}>{n.label} ×</button>)}
      </div>}
      {nodes.length < 2 ? <small>Add two concepts to draw an arrow.</small> :
        <form className="arrow-builder" onSubmit={event => {
          event.preventDefault();
          const data = new FormData(event.currentTarget);
          const from = String(data.get("from")), to = String(data.get("to"));
          const name = String(data.get("label")).trim();
          if (from === to || !name) return setError("Choose different endpoints and name their connection.");
          if (edges.some(e => e.from === from && e.to === to && e.label === name))
            return setError("This arrow is already in your sketch.");
          setEdges([...edges, {id: crypto.randomUUID(), from, to, label: name}]);
          edited();
          event.currentTarget.querySelector("input")!.value = "";
        }}>
          {["From", "To"].map((name,i) => <label key={name}>{name}
            <select name={name.toLowerCase()} defaultValue={nodes[i].id}>
              {nodes.map(n => <option key={n.id} value={n.id}>{n.label}</option>)}
            </select>
          </label>)}
          <input name="label" aria-label="Relationship" placeholder="Relationship" maxLength={120} required />
          <button>Add arrow</button>
        </form>}
      {edges.map(e => <button className="sketch-link" key={e.id} onClick={() => {
        setEdges(edges.filter(item => item !== e)); edited();
      }}>{label(e.from)} → {e.label} → {label(e.to)} ×</button>)}
      <button className="solid" disabled={!nodes.length} onClick={compare}
        title={!nodes.length ? "Add at least one concept to compare." : undefined}>
        {busy ? "Comparing…" : "Compare sketch"}
      </button>
      <small>{nodes.length ? "Compare unlocks the Critique Overlay against the edition’s verified diagram." :
        "Prerequisite: add at least one concept to unlock the Critique Overlay."}</small>
    </fieldset>}
    {step === 1 && findings && <>
      <h3>Compare with the edition</h3>
      <p>{findings.length ? "Missing links may reflect a simplification. Check the source before revising." :
        "No comparisons are available for these concepts."}</p>
      {findings.map((finding,i) => <div key={i} className="finding" data-kind={finding.classification}>
        <small className="badge">{pins[finding.classification]}</small>
        <p>{"userFrom" in finding && <>{label(finding.userFrom ?? finding.blueprintFrom)} → </>}
          {finding.label}
          {"userTo" in finding && <> → {label(finding.userTo ?? finding.blueprintTo)}</>}</p>
        <small>{finding.sourceStatus}</small>
        {finding.sourceAnchors.map(({page, range, quote}) => quote ?
          cite({page, range, quote}, finding.sourceStatus ?? undefined) : <small key={page}> p. {page}</small>)}
      </div>)}
      <button className="solid" onClick={() => setStep(2)}>Clean Reconstruction →</button>
    </>}
    {step === 2 && reconstruction && <>
      <h3>Clean reconstruction</h3>
      {!!reconstruction.length && <p>Keep this text outline of the diagram and a link back to this beat.</p>}
      {!reconstruction.length && <p>This beat has too little linked evidence for a reconstruction.</p>}
      {reconstruction.map((line,i) => <p className="reconstructed" key={i}>{line}</p>)}
      <button className="solid" disabled={full || !reconstruction.length}
        onClick={() => send(reconstruction.join("\n"))}>{full ? "Keep Card full" : "Send to Keep Card"}</button>
    </>}
    {error && <p role="alert">{error}</p>}
  </section>;
}
